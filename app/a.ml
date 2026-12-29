let add(n, m) = n + m in
let inc(n) = n + 1 in
let i(n) = n in
add(inc(1), i(let x = 1 in x + 2))
