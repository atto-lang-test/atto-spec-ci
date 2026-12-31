//! Typed hardware IR: the contract between front ends and RTL back ends.
//!
//! Every value carries an explicit bit width. A [`Module`] can only be built
//! inside this crate, by a front end that has admitted the source, so back
//! ends never see an unchecked program. When the canonical AttoLang front end
//! can express fixed-width types, it lowers into this IR and the standalone
//! scalar parser in [`crate::frontend`] is retired.

/// Maximum depth of an admitted expression tree. Back ends may recurse.
pub const MAX_EXPR_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// Checked addition: overflow is a fault, never a wrapped value.
    Add,
    /// Checked subtraction: a negative result is a fault.
    Sub,
    /// Addition modulo the operand width, requested by name.
    WrappingAdd,
    /// Subtraction modulo the operand width, requested by name.
    WrappingSub,
    And,
    Or,
    Xor,
}

impl BinOp {
    /// Whether this operation can fault.
    pub fn is_checked(self) -> bool {
        matches!(self, BinOp::Add | BinOp::Sub)
    }
    /// The RTL operator.
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add | BinOp::WrappingAdd => "+",
            BinOp::Sub | BinOp::WrappingSub => "-",
            BinOp::And => "&",
            BinOp::Or => "|",
            BinOp::Xor => "^",
        }
    }
}

/// An unsigned, fixed-width combinational expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Input {
        name: String,
        width: u32,
    },
    Literal {
        value: u64,
        width: u32,
    },
    /// Equal-width comparison selects one of two equal-width values.
    Mux {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
        width: u32,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        width: u32,
    },
}

impl Expr {
    pub fn width(&self) -> u32 {
        match self {
            Expr::Input { width, .. }
            | Expr::Literal { width, .. }
            | Expr::Mux { width, .. }
            | Expr::Binary { width, .. } => *width,
        }
    }

    /// Whether any operation in this tree can fault.
    pub fn may_fault(&self) -> bool {
        match self {
            Expr::Input { .. } | Expr::Literal { .. } => false,
            Expr::Mux {
                lhs, rhs, yes, no, ..
            } => [lhs, rhs, yes, no].into_iter().any(|e| e.may_fault()),
            Expr::Binary { op, lhs, rhs, .. } => {
                op.is_checked() || lhs.may_fault() || rhs.may_fault()
            }
        }
    }
}

/// Why [`Module::evaluate`] produced no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalError {
    /// Wrong number of inputs, or a value that does not fit its port.
    BadInput,
    /// A checked operation overflowed. The RTL raises `out_fault`.
    Fault,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub width: u32,
}

/// One admitted pure combinational function: inputs in, one result out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub(crate) name: String,
    pub(crate) inputs: Vec<Port>,
    pub(crate) result_width: u32,
    pub(crate) body: Expr,
}

impl Module {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn inputs(&self) -> &[Port] {
        &self.inputs
    }
    pub fn result_width(&self) -> u32 {
        self.result_width
    }
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// Reference semantics: evaluate the module on input values given in
    /// port order. Only a selected conditional arm is evaluated, so an
    /// overflow in the other arm is not a fault.
    pub fn evaluate(&self, inputs: &[u64]) -> Result<u64, EvalError> {
        if inputs.len() != self.inputs.len() {
            return Err(EvalError::BadInput);
        }
        for (port, value) in self.inputs.iter().zip(inputs) {
            if *value > mask(port.width) {
                return Err(EvalError::BadInput);
            }
        }
        eval(&self.body, &self.inputs, inputs)
    }
}

fn mask(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

fn eval(e: &Expr, ports: &[Port], values: &[u64]) -> Result<u64, EvalError> {
    Ok(match e {
        Expr::Input { name, .. } => {
            let i = ports
                .iter()
                .position(|p| &p.name == name)
                .expect("admitted input");
            values[i]
        }
        Expr::Literal { value, .. } => *value,
        Expr::Mux {
            lhs, rhs, yes, no, ..
        } => {
            let equal = eval(lhs, ports, values)? == eval(rhs, ports, values)?;
            eval(if equal { yes } else { no }, ports, values)?
        }
        Expr::Binary {
            op,
            lhs,
            rhs,
            width,
        } => {
            let (a, b) = (eval(lhs, ports, values)?, eval(rhs, ports, values)?);
            let v = match op {
                BinOp::Add => a
                    .checked_add(b)
                    .filter(|&v| v <= mask(*width))
                    .ok_or(EvalError::Fault)?,
                BinOp::Sub => a.checked_sub(b).ok_or(EvalError::Fault)?,
                BinOp::WrappingAdd => a.wrapping_add(b),
                BinOp::WrappingSub => a.wrapping_sub(b),
                BinOp::And => a & b,
                BinOp::Or => a | b,
                BinOp::Xor => a ^ b,
            };
            v & mask(*width)
        }
    })
}
