#include "ayo.h"

/* ------------------------------------------------------------------------- */
/* Numeric literal parsing                                                   */
/* ------------------------------------------------------------------------- */

static void trim_utf8_span(const char *s, size_t len, size_t *out_start, size_t *out_end)
{
    size_t i = 0, first = SIZE_MAX, last = 0;
    while (i < len) {
        size_t start = i;
        uint32_t cp;
        if (!utf8_decode(s, len, &i, &cp)) {
            i++;
            cp = 0xFFFD;
        }
        if (!utf8_is_space(cp)) {
            if (first == SIZE_MAX) first = start;
            last = i;
        }
    }
    if (first == SIZE_MAX) {
        *out_start = *out_end = 0;
    } else {
        *out_start = first;
        *out_end = last;
    }
}

int parse_number_text(const char *text, size_t len, double *out)
{
    size_t start, end;
    trim_utf8_span(text, len, &start, &end);
    if (start == end) return 0;

    Buf clean;
    buf_init(&clean);
    for (size_t i = start; i < end; i++) {
        if (text[i] != '_') buf_append_char(&clean, text[i]);
    }
    size_t n = 0;
    char *s = buf_take(&clean, &n);
    if (n == 0) {
        free(s);
        return 0;
    }

    int neg = 0;
    size_t p = 0;
    if (s[p] == '+' || s[p] == '-') {
        neg = (s[p] == '-');
        p++;
    }
    int base = 0;
    if (n - p >= 2 && s[p] == '0') {
        char b = s[p + 1];
        if (b == 'x' || b == 'X') base = 16;
        else if (b == 'b' || b == 'B') base = 2;
        else if (b == 'o' || b == 'O') base = 8;
        if (base) p += 2;
    }
    if (base) {
        if (p == n) {
            free(s);
            return 0;
        }
        double v = 0.0;
        for (size_t i = p; i < n; i++) {
            char c = s[i];
            int d;
            if (c >= '0' && c <= '9') d = c - '0';
            else if (c >= 'a' && c <= 'f') d = c - 'a' + 10;
            else if (c >= 'A' && c <= 'F') d = c - 'A' + 10;
            else {
                free(s);
                return 0;
            }
            if (d >= base) {
                free(s);
                return 0;
            }
            v = v * (double)base + (double)d;
        }
        *out = neg ? -v : v;
        free(s);
        return 1;
    }

    char *ep = NULL;
    errno = 0;
    double v = strtod(s, &ep);
    int ok = ep == s + n && ep != s;
    if (ok) *out = v;
    free(s);
    return ok;
}

int value_number_parse(const char *s, size_t len, double *out)
{
    return parse_number_text(s, len, out);
}

/* ------------------------------------------------------------------------- */
/* Parser                                                                    */
/* ------------------------------------------------------------------------- */

typedef struct Parser {
    Token *toks;
    int count;
    int pos;
    ParseError *err;
    jmp_buf jmp;
} Parser;

static void fail(Parser *p, int line, int incomplete, const char *fmt, ...)
    __attribute__((noreturn, format(printf, 4, 5)));

static void fail(Parser *p, int line, int incomplete, const char *fmt, ...)
{
    p->err->line = line;
    p->err->incomplete = incomplete;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(p->err->message, sizeof(p->err->message), fmt, ap);
    va_end(ap);
    longjmp(p->jmp, 1);
}

static Token *peek(Parser *p)
{
    return &p->toks[p->pos];
}

static Token *peek_at(Parser *p, int n)
{
    if (p->pos + n >= p->count) return NULL;
    return &p->toks[p->pos + n];
}

static TokType tt(Parser *p)
{
    return p->toks[p->pos].type;
}

static int match(Parser *p, TokType type)
{
    if (tt(p) == type) {
        p->pos++;
        return 1;
    }
    return 0;
}

static Token *advance(Parser *p)
{
    Token *t = &p->toks[p->pos];
    if (t->type != TOK_EOF) p->pos++;
    return t;
}

static int is_kw(Parser *p, const char *kw)
{
    Token *t = peek(p);
    return t->type == TOK_IDENT && strcmp(t->text, kw) == 0;
}

static int consume_kw(Parser *p, const char *kw)
{
    if (is_kw(p, kw)) {
        p->pos++;
        return 1;
    }
    return 0;
}

static void skip_newlines(Parser *p)
{
    while (tt(p) == TOK_NEWLINE) p->pos++;
}

static void skip_seps(Parser *p)
{
    while (tt(p) == TOK_NEWLINE || tt(p) == TOK_SEMI) p->pos++;
}

static void expect_type(Parser *p, TokType type, const char *what)
{
    if (tt(p) == type) {
        p->pos++;
        return;
    }
    int incomplete = tt(p) == TOK_EOF;
    fail(p, peek(p)->line, incomplete, "expected %s", what);
}

static char *expect_ident(Parser *p, const char *what)
{
    if (tt(p) != TOK_IDENT) {
        int incomplete = tt(p) == TOK_EOF;
        fail(p, peek(p)->line, incomplete, "expected %s", what);
    }
    return advance(p)->text;
}

static Expr *new_expr(ExprKind kind, int line)
{
    Expr *e = xmalloc(sizeof(*e));
    memset(e, 0, sizeof(*e));
    e->kind = kind;
    e->line = line;
    return e;
}

static Stmt *new_stmt(StmtKind kind, int line)
{
    Stmt *s = xmalloc(sizeof(*s));
    memset(s, 0, sizeof(*s));
    s->kind = kind;
    s->line = line;
    return s;
}

static void sl_push(StmtList *l, Stmt *s)
{
    if (l->count == l->cap) {
        l->cap = l->cap ? l->cap * 2 : 8;
        l->items = xrealloc(l->items, (size_t)l->cap * sizeof(Stmt *));
    }
    l->items[l->count++] = s;
}

typedef struct ExprVec {
    Expr **items;
    int count;
    int cap;
} ExprVec;

static void ev_push(ExprVec *v, Expr *e)
{
    if (v->count == v->cap) {
        v->cap = v->cap ? v->cap * 2 : 8;
        v->items = xrealloc(v->items, (size_t)v->cap * sizeof(Expr *));
    }
    v->items[v->count++] = e;
}

typedef struct StrVec {
    char **items;
    int count;
    int cap;
} StrVec;

static void sv_push(StrVec *v, char *s)
{
    if (v->count == v->cap) {
        v->cap = v->cap ? v->cap * 2 : 8;
        v->items = xrealloc(v->items, (size_t)v->cap * sizeof(char *));
    }
    v->items[v->count++] = s;
}

static StmtList parse_block(Parser *p);
static StmtList parse_braced_block(Parser *p);
static Stmt *parse_stmt(Parser *p);
static Expr *parse_expr(Parser *p);

static int at_block_end(Parser *p)
{
    return tt(p) == TOK_EOF || tt(p) == TOK_RBRACE;
}

static int at_statement_end(Parser *p)
{
    TokType t = tt(p);
    return t == TOK_NEWLINE || t == TOK_SEMI || t == TOK_RBRACE || t == TOK_EOF ||
           is_kw(p, "bibẹẹkọ");
}

static void parse_params(Parser *p, StrVec *params)
{
    expect_type(p, TOK_LPAREN, "'('");
    skip_newlines(p);
    if (match(p, TOK_RPAREN)) return;
    for (;;) {
        skip_newlines(p);
        char *name = expect_ident(p, "parameter name");
        if (tt(p) == TOK_COLON) {
            fail(p, peek(p)->line, 0,
                 "static type annotations are not supported in Ayo");
        }
        sv_push(params, name);
        skip_newlines(p);
        if (match(p, TOK_COMMA)) {
            skip_newlines(p);
            if (match(p, TOK_RPAREN)) break;
            continue;
        }
        if (match(p, TOK_RPAREN)) break;
        fail(p, peek(p)->line, tt(p) == TOK_EOF,
             "expected ',' or ')' in parameter list");
    }
}

static Stmt *parse_fn_def(Parser *p)
{
    int line = peek(p)->line;
    advance(p); /* iṣẹ */
    char *name = expect_ident(p, "function name");
    StrVec params = {0};
    parse_params(p, &params);
    skip_newlines(p);
    StmtList body = parse_block(p);
    FuncDef *def = xmalloc(sizeof(*def));
    memset(def, 0, sizeof(*def));
    def->name = name;
    def->params = params.items;
    def->nparams = params.count;
    def->body = body;
    def->line = line;
    Stmt *s = new_stmt(STMT_FUNCDEF, line);
    s->as.funcdef = def;
    return s;
}

static Stmt *parse_let(Parser *p)
{
    int line = peek(p)->line;
    int mutable = is_kw(p, "ayipada");
    advance(p);
    char *name = expect_ident(p, "variable name");
    if (tt(p) == TOK_COLON) {
        fail(p, peek(p)->line, 0,
             "static type annotations are not supported in Ayo");
    }
    if (tt(p) != TOK_ASSIGN) {
        fail(p, line, tt(p) == TOK_EOF,
             "variable declaration needs an assignment");
    }
    advance(p);
    skip_newlines(p);
    Expr *value = parse_expr(p);
    Stmt *s = new_stmt(STMT_LET, line);
    s->as.let.name = name;
    s->as.let.value = value;
    s->as.let.mutable = mutable;
    return s;
}

static Stmt *parse_if(Parser *p)
{
    int line = peek(p)->line;
    advance(p); /* bi */
    Expr *cond = parse_expr(p);
    skip_newlines(p);
    StmtList then_body = parse_braced_block(p);
    skip_newlines(p);
    StmtList else_body = {0};
    if (consume_kw(p, "bibẹẹkọ")) {
        skip_newlines(p);
        else_body = parse_braced_block(p);
    }
    Stmt *s = new_stmt(STMT_IF, line);
    s->as.ifs.cond = cond;
    s->as.ifs.then_body = then_body;
    s->as.ifs.else_body = else_body;
    return s;
}

static Stmt *parse_while(Parser *p)
{
    int line = peek(p)->line;
    advance(p); /* nigba */
    Expr *cond = parse_expr(p);
    skip_newlines(p);
    StmtList body = parse_braced_block(p);
    Stmt *s = new_stmt(STMT_WHILE, line);
    s->as.while_stmt.cond = cond;
    s->as.while_stmt.body = body;
    return s;
}

static Stmt *parse_for(Parser *p)
{
    int line = peek(p)->line;
    advance(p); /* fun */
    char *name = expect_ident(p, "loop variable");
    if (!consume_kw(p, "ninu")) {
        fail(p, line, tt(p) == TOK_EOF, "expected 'in' after loop variable");
    }
    Expr *iter = parse_expr(p);
    skip_newlines(p);
    StmtList body = parse_braced_block(p);
    Stmt *s = new_stmt(STMT_FOR, line);
    s->as.for_stmt.name = name;
    s->as.for_stmt.iter = iter;
    s->as.for_stmt.body = body;
    return s;
}

static StmtList parse_braced_block(Parser *p)
{
    skip_newlines(p);
    expect_type(p, TOK_LBRACE, "'{'");
    StmtList list = {0};
    for (;;) {
        skip_seps(p);
        if (tt(p) == TOK_RBRACE) {
            p->pos++;
            break;
        }
        if (tt(p) == TOK_EOF) {
            fail(p, peek(p)->line, 1, "unclosed block");
        }
        sl_push(&list, parse_stmt(p));
    }
    return list;
}

static StmtList parse_block(Parser *p)
{
    skip_newlines(p);
    return parse_braced_block(p);
}

static Stmt *parse_stmt(Parser *p)
{
    int line = peek(p)->line;
    if (tt(p) == TOK_LBRACE) {
        StmtList body = parse_braced_block(p);
        Stmt *s = new_stmt(STMT_BLOCK, line);
        s->as.block = body;
        return s;
    }
    if (is_kw(p, "bi")) return parse_if(p);
    if (is_kw(p, "nigba")) return parse_while(p);
    if (is_kw(p, "fun")) return parse_for(p);
    if (is_kw(p, "iṣẹ")) {
        Token *a = peek_at(p, 1);
        Token *b = peek_at(p, 2);
        if (a && a->type == TOK_IDENT && b && b->type == TOK_LPAREN) {
            return parse_fn_def(p);
        }
    }
    if (is_kw(p, "ayipada") || is_kw(p, "je")) return parse_let(p);
    if (is_kw(p, "pada")) {
        advance(p);
        Stmt *s = new_stmt(STMT_RETURN, line);
        if (at_statement_end(p)) {
            s->as.return_value = NULL;
        } else {
            s->as.return_value = parse_expr(p);
        }
        return s;
    }
    if (is_kw(p, "da")) {
        advance(p);
        return new_stmt(STMT_BREAK, line);
    }
    if (is_kw(p, "tesiwaju")) {
        advance(p);
        return new_stmt(STMT_CONTINUE, line);
    }
    if (at_block_end(p)) {
        fail(p, line, tt(p) == TOK_EOF, "unexpected end of block");
    }

    Expr *lhs = parse_expr(p);
    if (match(p, TOK_ASSIGN)) {
        skip_newlines(p);
        Expr *rhs = parse_expr(p);
        if (lhs->kind != EXPR_VAR && lhs->kind != EXPR_INDEX) {
            fail(p, line, 0, "invalid assignment target");
        }
        Stmt *s = new_stmt(STMT_ASSIGN, line);
        s->as.assign.target = lhs;
        s->as.assign.value = rhs;
        return s;
    }
    Stmt *s = new_stmt(STMT_EXPR, line);
    s->as.expr = lhs;
    return s;
}

static int binary_op_at(Parser *p, BinaryOp *op, int *prec)
{
    switch (tt(p)) {
    case TOK_PIPEPIPE: *op = BIN_OR; *prec = 1; return 1;
    case TOK_AMPAMP: *op = BIN_AND; *prec = 2; return 1;
    case TOK_PIPE: *op = BIN_BITOR; *prec = 3; return 1;
    case TOK_CARET: *op = BIN_BITXOR; *prec = 4; return 1;
    case TOK_AMP: *op = BIN_BITAND; *prec = 5; return 1;
    case TOK_EQEQ: *op = BIN_EQ; *prec = 6; return 1;
    case TOK_NEQ: *op = BIN_NE; *prec = 6; return 1;
    case TOK_LT: *op = BIN_LT; *prec = 7; return 1;
    case TOK_LE: *op = BIN_LE; *prec = 7; return 1;
    case TOK_GT: *op = BIN_GT; *prec = 7; return 1;
    case TOK_GE: *op = BIN_GE; *prec = 7; return 1;
    case TOK_SHL: *op = BIN_SHL; *prec = 8; return 1;
    case TOK_SHR: *op = BIN_SHR; *prec = 8; return 1;
    case TOK_PLUS: *op = BIN_ADD; *prec = 9; return 1;
    case TOK_MINUS: *op = BIN_SUB; *prec = 9; return 1;
    case TOK_STAR: *op = BIN_MUL; *prec = 10; return 1;
    case TOK_SLASH: *op = BIN_DIV; *prec = 10; return 1;
    case TOK_PERCENT: *op = BIN_MOD; *prec = 10; return 1;
    case TOK_STARSTAR: *op = BIN_POW; *prec = 12; return 1;
    default: break;
    }
    if (is_kw(p, "ati")) {
        *op = BIN_AND;
        *prec = 2;
        return 1;
    }
    if (is_kw(p, "tabi")) {
        *op = BIN_OR;
        *prec = 1;
        return 1;
    }
    return 0;
}

static Expr *parse_unary_impl(Parser *p);

static Expr *parse_binary(Parser *p, int min_prec)
{
    Expr *lhs = parse_unary_impl(p);
    for (;;) {
        BinaryOp op;
        int prec;
        if (!binary_op_at(p, &op, &prec) || prec < min_prec) break;
        int line = peek(p)->line;
        advance(p);
        skip_newlines(p);
        Expr *rhs = (op == BIN_POW) ? parse_binary(p, prec)
                                    : parse_binary(p, prec + 1);
        Expr *e = new_expr(EXPR_BINARY, line);
        e->as.binary.op = op;
        e->as.binary.left = lhs;
        e->as.binary.right = rhs;
        lhs = e;
    }
    return lhs;
}

static Expr *parse_primary(Parser *p)
{
    Token *t = peek(p);
    int line = t->line;
    if (t->type == TOK_NUMBER) {
        advance(p);
        Expr *e = new_expr(EXPR_NUMBER, line);
        e->as.number = t->number;
        return e;
    }
    if (t->type == TOK_STRING) {
        advance(p);
        Expr *e = new_expr(EXPR_STRING, line);
        e->as.string.data = t->text;
        e->as.string.len = t->len;
        return e;
    }
    if (t->type == TOK_IDENT) {
        if (is_kw(p, "ooto")) {
            advance(p);
            Expr *e = new_expr(EXPR_BOOL, line);
            e->as.boolean = 1;
            return e;
        }
        if (is_kw(p, "iro")) {
            advance(p);
            Expr *e = new_expr(EXPR_BOOL, line);
            e->as.boolean = 0;
            return e;
        }
        if (is_kw(p, "kosi")) {
            advance(p);
            return new_expr(EXPR_NIL, line);
        }
        if (is_kw(p, "iṣẹ") && peek_at(p, 1) && peek_at(p, 1)->type == TOK_LPAREN) {
            advance(p);
            StrVec params = {0};
            parse_params(p, &params);
            skip_newlines(p);
            StmtList body = parse_block(p);
            Expr *e = new_expr(EXPR_LAMBDA, line);
            e->as.lambda.name = xstrdup("<lambda>");
            e->as.lambda.params = params.items;
            e->as.lambda.nparams = params.count;
            e->as.lambda.body = body;
            return e;
        }
        advance(p);
        Expr *e = new_expr(EXPR_VAR, line);
        e->as.name = t->text;
        return e;
    }
    if (t->type == TOK_LPAREN) {
        advance(p);
        skip_newlines(p);
        Expr *e = parse_expr(p);
        skip_newlines(p);
        expect_type(p, TOK_RPAREN, "')'");
        return e;
    }
    if (t->type == TOK_LBRACKET) {
        advance(p);
        skip_newlines(p);
        ExprVec items = {0};
        if (!match(p, TOK_RBRACKET)) {
            for (;;) {
                skip_newlines(p);
                ev_push(&items, parse_expr(p));
                skip_newlines(p);
                if (match(p, TOK_COMMA)) {
                    skip_newlines(p);
                    if (match(p, TOK_RBRACKET)) break;
                    continue;
                }
                if (match(p, TOK_RBRACKET)) break;
                fail(p, peek(p)->line, tt(p) == TOK_EOF,
                     "expected ',' or ']' in list");
            }
        }
        Expr *e = new_expr(EXPR_LIST, line);
        e->as.list.items = items.items;
        e->as.list.count = items.count;
        return e;
    }
    fail(p, line, t->type == TOK_EOF, "expected an expression");
}

static Expr *parse_postfix(Parser *p)
{
    Expr *e = parse_primary(p);
    for (;;) {
        if (tt(p) == TOK_LPAREN) {
            int line = peek(p)->line;
            advance(p);
            skip_newlines(p);
            ExprVec args = {0};
            if (!match(p, TOK_RPAREN)) {
                for (;;) {
                    skip_newlines(p);
                    ev_push(&args, parse_expr(p));
                    skip_newlines(p);
                    if (match(p, TOK_COMMA)) {
                        skip_newlines(p);
                        if (match(p, TOK_RPAREN)) break;
                        continue;
                    }
                    if (match(p, TOK_RPAREN)) break;
                    fail(p, peek(p)->line, tt(p) == TOK_EOF,
                         "expected ',' or ')' in call");
                }
            }
            Expr *call = new_expr(EXPR_CALL, line);
            call->as.call.callee = e;
            call->as.call.args = args.items;
            call->as.call.count = args.count;
            e = call;
        } else if (tt(p) == TOK_LBRACKET) {
            int line = peek(p)->line;
            advance(p);
            skip_newlines(p);
            Expr *idx = parse_expr(p);
            skip_newlines(p);
            expect_type(p, TOK_RBRACKET, "']'");
            Expr *ix = new_expr(EXPR_INDEX, line);
            ix->as.index.target = e;
            ix->as.index.index = idx;
            e = ix;
        } else {
            break;
        }
    }
    return e;
}

static Expr *parse_unary_impl(Parser *p)
{
    int line = peek(p)->line;
    UnaryOp op;
    int have = 1;
    if (tt(p) == TOK_MINUS) op = UNARY_NEG;
    else if (tt(p) == TOK_TILDE) op = UNARY_BITNOT;
    else if (tt(p) == TOK_BANG || is_kw(p, "ko")) op = UNARY_NOT;
    else have = 0;
    if (have) {
        advance(p);
        skip_newlines(p);
        Expr *inner = parse_unary_impl(p);
        Expr *e = new_expr(EXPR_UNARY, line);
        e->as.unary.op = op;
        e->as.unary.inner = inner;
        return e;
    }
    return parse_postfix(p);
}

static Expr *parse_expr(Parser *p)
{
    return parse_binary(p, 0);
}

static Program *parse_program(Parser *p)
{
    StmtList list = {0};
    for (;;) {
        skip_seps(p);
        if (tt(p) == TOK_EOF) break;
        sl_push(&list, parse_stmt(p));
    }
    Program *prog = xmalloc(sizeof(*prog));
    prog->body = list;
    return prog;
}

Program *parse_source(const char *source, ParseError *err)
{
    memset(err, 0, sizeof(*err));
    Token *tokens = NULL;
    int count = 0;
    if (lex_source(source, &tokens, &count, err) != 0) return NULL;

    Parser p;
    memset(&p, 0, sizeof(p));
    p.toks = tokens;
    p.count = count;
    p.pos = 0;
    p.err = err;
    if (setjmp(p.jmp) != 0) return NULL;
    return parse_program(&p);
}
