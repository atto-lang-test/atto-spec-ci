# Actors declare their state in `state { }`

Status: rule 1 is an owner ruling, 2027-01-01. The rest is **PROPOSED**.

## Ruling

1. **An actor has no plain fields. Its state is declared in `state { }`.** This
   holds for every kind of actor: ordinary, `serial`, `isolated`, `shared` and
   `untrusted`.

   ```atto
   define isolated actor Counter as
     state {
       let int count = 0;
     }

     receive(ActorMail<int> mail): void using state.write {
       self.handle_state(critical-write |s| -> { set s.count <- s.count + mail.value; });
     }
   end
   ```

   Plain fields were considered for `serial` actors only, and that idea was
   dropped. The words "or as plain fields" in the text of 2026-12-31 were left
   over from it. The ruling of that day stands otherwise: every actor reaches its
   state through `handle_state`.

## Proposed details

2. A `let`, `val` or `var` directly in an actor body is a compile error. The
   message names the field and says to declare it in `state { }`.
3. A `const` with a compile-time value is not state and may stay in the body.
4. Parameters of `init` are not fields. `init` stores what it wants to keep in
   the state, through `handle_state`.
5. `state { }` holds every type that an actor may own: numbers, `String`, arrays,
   inverted arrays, objects, enums and `ActorRef`. Otherwise an actor would have
   no place to keep them.
6. Fields in the block are not marked `mut`. `handle_state(critical-write ...)`
   decides who may write, also into an array.
7. A field keeps its rules when it moves into the block: a receive still overlaps
   other receives unless the actor is `serial`, and the fields of the block are
   what a hot upgrade carries over.

Classes are not affected. They keep ordinary fields.

## Order of the work

Each compiler still accepts plain fields, apart from Java for `isolated` actors.
About 100 programs in each of Cranelift, LLVM and .NET use them (counted with a
text search on 2027-01-01). So:

1. `state { }` holds every type in rule 5.
2. The programs, examples and documents move their fields into `state { }`.
3. The compiler refuses plain fields.

Known gaps, checked with small programs on 2027-01-01:

- Cranelift, LLVM and .NET refuse a class value and an `Option` in an actor, in
  the block and as a plain field. .NET also refuses `double`.
- Java takes only some types in the block, such as `int`, `bool` and `String`, and
  refuses an actor that has both the block and a parent.
