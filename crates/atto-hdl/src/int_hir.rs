//! Typed IR for the `int` profile: files of functions over `int` and `bool`.
//!
//! `int` is a signed 64-bit value and `bool` is one bit; neither converts to
//! the other. As in [`crate::hir`], only a front end in this crate can build a
//! [`Library`], so back ends never see an unchecked program.

pub use crate::hir::EvalError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Bool(bool),
}

impl Value {
    pub fn ty(self) -> Ty {
        match self {
            Value::Int(_) => Ty::Int,
            Value::Bool(_) => Ty::Bool,
        }
    }
}

/// Checked arithmetic: overflow is a fault, never a wrapped value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Sub,
}

impl ArithOp {
    pub fn apply(self, a: i64, b: i64) -> Option<i64> {
        match self {
            ArithOp::Add => a.checked_add(b),
            ArithOp::Sub => a.checked_sub(b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicOp {
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Input {
        name: String,
        ty: Ty,
    },
    Const(Value),
    /// Both operands are `int`.
    Arith {
        op: ArithOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Both operands have the same type, and orderings are on `int` only.
    Compare {
        op: CmpOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Short-circuiting: a fault in `rhs` counts only when `rhs` is reached.
    Logic {
        op: LogicOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Not(Box<Expr>),
}

impl Expr {
    pub fn ty(&self) -> Ty {
        match self {
            Expr::Input { ty, .. } => *ty,
            Expr::Const(v) => v.ty(),
            Expr::Arith { .. } => Ty::Int,
            Expr::Compare { .. } | Expr::Logic { .. } | Expr::Not(_) => Ty::Bool,
        }
    }

    fn children(&self) -> Vec<&Expr> {
        match self {
            Expr::Input { .. } | Expr::Const(_) => vec![],
            Expr::Not(e) => vec![e],
            Expr::Arith { lhs, rhs, .. }
            | Expr::Compare { lhs, rhs, .. }
            | Expr::Logic { lhs, rhs, .. } => vec![lhs, rhs],
        }
    }

    pub fn may_fault(&self) -> bool {
        matches!(self, Expr::Arith { .. }) || self.children().iter().any(|e| e.may_fault())
    }

    pub(crate) fn depth(&self) -> usize {
        1 + self.children().iter().map(|e| e.depth()).max().unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
}

/// One function. It becomes one combinational hardware module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub(crate) name: String,
    pub(crate) params: Vec<Param>,
    pub(crate) body: Expr,
}

impl Function {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn params(&self) -> &[Param] {
        &self.params
    }
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// Reference semantics on arguments given in parameter order.
    pub fn evaluate(&self, args: &[Value]) -> Result<Value, EvalError> {
        let types = self.params.iter().map(|p| p.ty);
        if !types.eq(args.iter().map(|a| a.ty())) {
            return Err(EvalError::BadInput);
        }
        self.eval(&self.body, args)
    }

    fn eval(&self, e: &Expr, args: &[Value]) -> Result<Value, EvalError> {
        let int = |e: &Expr| match self.eval(e, args)? {
            Value::Int(v) => Ok(v),
            Value::Bool(_) => unreachable!("admitted int operand"),
        };
        let boolean = |e: &Expr| match self.eval(e, args)? {
            Value::Bool(v) => Ok(v),
            Value::Int(_) => unreachable!("admitted bool operand"),
        };
        Ok(match e {
            Expr::Input { name, .. } => {
                let i = self.params.iter().position(|p| &p.name == name);
                args[i.expect("admitted input")]
            }
            Expr::Const(v) => *v,
            Expr::Arith { op, lhs, rhs } => {
                let (a, b) = (int(lhs)?, int(rhs)?);
                Value::Int(op.apply(a, b).ok_or(EvalError::Fault)?)
            }
            Expr::Compare { op, lhs, rhs } => {
                let (a, b) = match lhs.ty() {
                    Ty::Int => (int(lhs)?, int(rhs)?),
                    Ty::Bool => (boolean(lhs)? as i64, boolean(rhs)? as i64),
                };
                Value::Bool(match op {
                    CmpOp::Eq => a == b,
                    CmpOp::Ne => a != b,
                    CmpOp::Lt => a < b,
                    CmpOp::Le => a <= b,
                    CmpOp::Gt => a > b,
                    CmpOp::Ge => a >= b,
                })
            }
            Expr::Logic { op, lhs, rhs } => Value::Bool(match op {
                LogicOp::And => boolean(lhs)? && boolean(rhs)?,
                LogicOp::Or => boolean(lhs)? || boolean(rhs)?,
            }),
            Expr::Not(e) => Value::Bool(!boolean(e)?),
        })
    }
}

/// The functions of one admitted file, in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    pub(crate) functions: Vec<Function>,
}

impl Library {
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }
    pub fn function(&self, name: &str) -> Option<&Function> {
        self.functions.iter().find(|f| f.name == name)
    }
}
