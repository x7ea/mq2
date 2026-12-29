let add(n, m) = n + m in
let inc(n) = add(n, 1) in

let _ = puts("Hello, world!") in

let i(n) = n in
let k(n, m) = n in

let _ = putf(add(1.0, 2.5)) in
let y = i(let x = 1 in x + 2) in
k(inc(y), 3.14)
