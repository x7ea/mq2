let add(n, m) = n + m in
let inc(n) = add(n, 1) in

let i(n) = n in
let k(n, m) = n in

let _ = add(1.0, 2.3) in
let y = i(let x = 1 in x + 2) in
k(inc(y), 1.0)
