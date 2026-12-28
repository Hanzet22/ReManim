-- demo.hs — sample program Haskell untuk ReManim.
-- Pemakaian : remanim prog haskell @progs/demo.hs
-- Kebutuhan : binary `runghc` (atau `ghc`) di PATH.
-- Output    : "5050" — jumlah 1..100; baris terakhir stdout di-parse
--             menjadi ProgValue::Number, dan bila argumen out.png
--             diberikan akan dirender sebagai teks "= 5050".
main = print (sum [1..100])
