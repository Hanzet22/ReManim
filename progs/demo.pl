# demo.pl — sample program Perl untuk ReManim.
# Pemakaian : remanim prog perl @progs/demo.pl
# Kebutuhan : binary `perl` di PATH.
# Output    : "[2, 4, 6, 8, 10]" — hasil map { $_ * 2 } 1..5;
#             baris terakhir stdout di-parse menjadi ProgValue::List.
print "[", join(", ", map { $_ * 2 } 1..5), "\n";
