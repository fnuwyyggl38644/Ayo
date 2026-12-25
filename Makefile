CC ?= cc
RUSTC ?= rustc
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -Wpedantic
LDLIBS ?= -lm

AYO_SRC := 后端语言/解释器/源码/lexer.c 后端语言/解释器/源码/parser.c 后端语言/解释器/源码/runtime.c 后端语言/解释器/源码/builtins.c 后端语言/解释器/源码/main.c
AYO_HDR := 后端语言/解释器/源码/ayo.h
BROWSER_SRC := $(wildcard 前端语言/浏览器/源码/*.rs) 前端语言/解释器/frontend.rs
FRONTEND_SRC := 前端语言/示例/frontend.ayoui

.PHONY: all interpreter browser check check-browser clean

all: interpreter

interpreter: 后端语言/解释器/ayo

后端语言/解释器/ayo: $(AYO_SRC) $(AYO_HDR)
	$(CC) $(CFLAGS) $(AYO_SRC) -o $@ $(LDLIBS)

browser: 前端语言/浏览器/ayo-browser

前端语言/浏览器/ayo-browser: $(BROWSER_SRC) $(FRONTEND_SRC)
	$(RUSTC) --edition 2021 -O -D warnings 前端语言/浏览器/源码/main.rs -o $@

check: interpreter
	./后端语言/解释器/ayo run 后端语言/示例/feature.ayo
	./后端语言/解释器/ayo run 后端语言/示例/recursion.ayo
	./后端语言/解释器/ayo run 后端语言/示例/io.ayo

check-browser: browser
	./前端语言/浏览器/ayo-browser frontend 前端语言/示例/frontend.ayoui
	./前端语言/浏览器/ayo-browser frontend 前端语言/示例/dawn.ayoui
	./前端语言/浏览器/ayo-browser render --out /tmp/ayo-browser-check.ppm --width 320 --height 200 --frontend 前端语言/示例/frontend.ayoui
	test -s /tmp/ayo-browser-check.ppm
	rm -f /tmp/ayo-browser-check.ppm

clean:
	rm -f 后端语言/解释器/ayo 前端语言/浏览器/ayo-browser
