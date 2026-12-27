"""Inductive safety checks for one activation under atomic interleaving.
Run with Python and z3-solver. Unbounded integer IDs never wrap or repeat.
A dispatch represents one possible entry into guest code, not its effects.
"""
from z3 import And, Or, Not, Implies, If, Bool, Int, IntSort, SetSort, Const
from z3 import SetAdd, SetDel, IsMember, EmptySet, Solver, sat, unsat, ForAll

limit, token, sibling = Int('limit'), Int('token'), Int('sibling')
empty = EmptySet(IntSort())

class State:
    def __init__(self, label):
        self.ready = Bool('ready'+label)
        self.closed = Bool('closed'+label)
        self.starts = Int('starts'+label)
        self.live = Const('live'+label, SetSort(IntSort()))
        self.drops = Int('drops'+label)

def inv(s):
    k = Int('k')
    return And(limit >= 0, s.starts >= 0, s.starts <= limit,
               Implies(s.starts > 0, s.ready),
               ForAll(k, Implies(IsMember(k,s.live), And(0 < k,k <= s.starts))),
               s.drops == If(And(s.closed,s.live == empty),1,0))

def init(s):
    return And(limit >= 0, Not(s.ready), Not(s.closed), s.starts == 0,
               s.live == empty, s.drops == 0)

def step(s,t,op,key,mutant=''):
    # 0 publish, 1 attempt, 2 finish (any outcome), 3 close. Others stutter.
    grant = And(op == 1, Not(s.closed), Or(s.ready,mutant=='early'),
                Or(s.starts < limit,mutant=='repeat'))
    finish = And(op == 2, IsMember(key,s.live))
    live = If(grant,SetAdd(s.live,s.starts+1),
              If(finish,SetDel(s.live,key),s.live))
    if mutant == 'replay':
        live = If(And(op == 2,Not(finish)), empty, live)
    retire = And(t.closed,t.live == empty,s.drops == 0)
    return And(t.ready == Or(s.ready,op == 0), t.closed == Or(s.closed,op == 3),
               t.starts == s.starts + If(grant,1,0),t.live == live,
               t.drops == s.drops + If(retire,1,0))

def check(name,expected,*constraints):
    q = Solver()
    q.set(timeout=10000)
    q.add(*constraints)
    result = q.check()
    print(name,result)
    if result != expected:
        raise SystemExit('unexpected solver result: '+name)

a,b = State('a'), State('b')
op = Int('op')
premise = [inv(a),step(a,b,op,token)]
check('base',unsat,init(a),Not(inv(a)))
check('induction',unsat,*premise,Not(inv(b)))
check('no early, repeated one-shot or closed entry',unsat,*premise,
      b.starts > a.starts,Or(Not(a.ready),a.closed,And(limit==1,a.starts>=1)))
check('spent token cannot finish again',unsat,*premise,op==2,
      Not(IsMember(token,a.live)),b.live != a.live)
check('completion preserves sibling',unsat,*premise,op==2,
      sibling != token,IsMember(sibling,a.live),Not(IsMember(sibling,b.live)))
check('no premature or repeated release',unsat,*premise,b.drops > a.drops,
      Or(a.drops > 0,Not(b.closed),b.live != empty))
check('close irreversible',unsat,*premise,a.closed,Not(b.closed))

def trace(bound,ops,mutant=''):
    states = [State(str(i)) for i in range(len(ops)+1)]
    rules = [init(states[0]),limit==bound]
    for i,(action,key) in enumerate(ops):
        rules.append(step(states[i],states[i+1],action,key,mutant))
    return rules,states[-1]

pub,call,close,done = (0,0),(1,0),(3,0),(2,1)
rules,end = trace(1,[pub,call,close,done])
check('legal one-shot',sat,*rules,end.starts==1,end.drops==1)
rules,end = trace(0,[close,close])
check('legal zero-call cleanup',sat,*rules,end.starts==0,end.drops==1)
for bug,limit_value,ops in [('early',1,[call]),('repeat',1,[pub,call,done,call]),
                             ('replay',2,[pub,call,call,close,done,done])]:
    for variant in ('',bug):
        rules,end = trace(limit_value,ops,variant)
        bad = end.drops==1 if bug=='replay' else end.starts==(2 if bug=='repeat' else 1)
        check(bug+(' mutant' if variant else ' protected'),sat if variant else unsat,*rules,bad)
