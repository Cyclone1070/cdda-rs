# Handoff

Updated every round. Tracked since round 196; the long record that ships is [parity.md](parity.md).

## Where the port stands

- Gate green at the uncraft commit: **3,272 workspace cases** (plus the 12 `eoc_programs` cases run by `--slow`), clippy quiet, docs consistent, oracle patch verifies byte for byte.
- The store is one `bevy_ecs::World`; the index is derived; no globals; no per-square arrays. Architecture gates in `sim_suite/architecture.rs`.
- **Test time is no longer the bottleneck**: the two census tests went 981 s -> 168 s (round 382), the whole suite is ~4 min, and a one-file edit loop is ~27 s on `cyc@elitedesk`.

## The current edge: multiple activities (P6)

Ported and gated in rounds 373-387:

- **The zone table**: eleven activities to eleven zone types (`multiple_work::zone_for_activity`), pinned row by row.
- **Spot finding**: `next_work_square` walks the zones of the activity's kind within `MAX_VIEW_DISTANCE`, filters with `can_work_at`, and takes the nearest by `square_dist`.
- **The gates**: butchering (corpse, unclaimed, `BUTCHER` 1 carried), mining (`MINEABLE` ground + a `DIG_TOOL` that is not a jackhammer, or a charged jackhammer), fishing (`FISHABLE`
  + `FISHING_ROD`), chopping (`TREE`/`t_trunk`/`t_stump` + `AXE`), mopping (liquid spill + `MOP`).
- **The cut end to end**: `start_the_work_here` sets the reference's `450 * 100 * (100-tool) * 6` moves with the practice fractions, `work_a_turn` walks or advances, and the finish
  splits across turns.

## Named gaps, in the order they should be closed

1. **The item predicate layer** - `is_tool`/`is_container` exist on the content's `ItemType`; the sim registry answers flags, qualities, charges and use actions, but nothing consumes
   the predicates yet. Disassembly, construction and the crafting errands all wait on it.
2. **The remaining P6 branches**: farm (plot options, seeds, growth flags), construction (blueprints), and the reading and crafting errands (`do_read`, `do_eread`, `do_craft`).
   Disassembly's data is complete: the uncraft dictionary is the reference's 2,925 entries - the 1,337 objects with their inheritance, `using` and group inlining, plus the two
   derivation rules (reversible craft recipes with their stated uncraft times, and a pulp recipe for every book with volume) - all verified entry for entry against a new oracle
   dump. The gate itself is ported and tested, and the dictionary is now **installed into a played world**: `install_item_data` builds it from the same three sources and maps the ids
   to the registry's numbers, once per process. The item claim is in too: `Claimed { by }` on the item holds the worker's entity, the gate skips another worker's claim, and a worker
   who stops qualifying loses his (`activity_var`'s erase-before-check). **Next**: the two remaining P6 branches. Farm has its clearing and tilling halves (terrain or furniture flags, `DIG`); its ripe and planting halves wait on item seed data and zone plot
options. Construction waits on blueprints.
3. **P3's behaviour model**: container contents exist (`pockets::Contents`, `Inside`), but repair, wear and tool charges as *rules* are still open.
4. **P4's named limits**: encumbrance is not modelled; the buffs' `bonus_container` numbers and an aim's damage weight are not loaded.

## Next round

1. Pick the next `can_do_activity_there` branch that the item layer now makes cheap.
2. Keep the parity record in step: one section per rule, with its reference lines and the mutation that proves its terms.
