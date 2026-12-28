let content = readFile("README.md") in
let _ = content |> println in
writeFile("file.txt", content)
