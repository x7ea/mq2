let add(n, m) = n + m in
let inc(n) = n + 1 in

let i(n) = n in
let k(n, m) = add(n, m) in

let _ = add(1.0, 2.3) in
let y = i(let x = 1 in x + 2) in
k(inc(1), 1.0)
