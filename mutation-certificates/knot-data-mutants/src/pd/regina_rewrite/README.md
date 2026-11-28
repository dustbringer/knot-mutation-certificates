# In-memory Regina-style rewrite

Run from `knot-data-examples-no-certificate-cli`.

```sh
cargo run --release --example regina_rewrite_height -- \
  --pd '[[1,5,2,4],[3,1,4,6],[5,3,6,2]]' --height 3 --quiet
```

The search accepts classical, planar PDs for a single knot. An empty PD
represents the zero-crossing unknot. The search keeps its state in RAM and
always distinguishes mirrors. Height is a finite nonnegative number of extra
crossings allowed above the original input PD. Every diagram expanded by the
search stays within that ceiling.

The example exhausts each lower height before returning diagrams at the
requested height. It uses deterministic R1/R2 reduction to compare result
PDs, then emits representatives first discovered at the requested height.
Their reduced crossing count can be below the ceiling.

## Selecting and reading results

- `--start` and `--end` select a zero-based range with an exclusive end.
  The defaults select all results. Use `--end inf` to exhaust the range.
  A finite end can stop the requested-height search once it finds that
  prefix. Lower heights are still exhausted first.
- `--pd-only` emits one PD array per line. The default emits JSON objects
  with an ID, a signature, the reduced PD, the raw source signature,
  and its first height.
- `--certificates` adds a move list to each JSON object. The list follows
  the actual discovery path and includes the final R1/R2 reductions. Each
  move names its Reidemeister move family and a zero-based slot on the current PD.
- `--pd -` reads the input PD from stdin. `--quiet` suppresses the
  statistics summary on stderr.

## Search order

Raw diagrams use Regina's second-generation binary signatures. The priority
queue prefers shorter signatures and uses the tie order of libstdc++'s
priority queue. For each selected diagram, the search tries R1 removals,
R2 removals, R3 moves, R1 additions, and R2 additions in Regina's order.
Raising the ceiling requeues sources with newly permitted additions and
keeps their existing move cursors. The empty unknot permits both curl signs.

The separate reduced-result registry stores each reduced signature once.
R1/R2 reduction gives a repeatable representative of a diagram. The same knot
can have several different reduced representatives.
