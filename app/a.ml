let add(n, m) = n + m in
let inc(n) = n + 1 in
let i(n) = n in
let _ = add(1.0, 2.3) in
add(inc(1), i(let x = 1 in x + 2))
