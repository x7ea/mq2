let "printf" = Int in

let add(n, m) = n + m in
let inc(n) = add(n, 1) in
let i(n) = n in
let k(n, m) = n in

let _ = printf("Hello, world!\n") in
let _ = printf("%g\n", add(1.0, 2.5)) in
let y = i(let x = 1 in x + 2) in
printf("%ld\n", k(inc(y), 3.14))
