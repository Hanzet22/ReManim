-- demo.lean — sample program Lean 4 untuk ReManim.
-- Pemakaian : remanim prog lean @progs/demo.lean
-- Kebutuhan : binary `lean` (Lean 4) di PATH — dijalankan `lean --run`.
-- Output    : 5050 — `#eval` mencetak langsung ke stdout;
--             (List.range 101).foldl (·+·) 0 = jumlah 0..100.
#eval (List.range 101).foldl (·+·) 0
