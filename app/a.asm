section .data

section .text
	global main

i:
	push rbp
	mov rbp, rsp
	sub rsp, 16
	mov [rbp-8], rdi
	mov rax, [rbp-8]
	push rax
	mov rax, 1
	mov r10, rax
	pop rax
	add rax, r10
	leave
	ret

main:
	push rbp
	mov rbp, rsp
	sub rsp, 0
	mov rax, 1
	push rax
	pop rdi
	lea rax, [0]
	mov r10, rax
	xor rax, rax
	call r10
	leave
	ret

