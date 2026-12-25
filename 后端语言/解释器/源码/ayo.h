/*
 * Ayo C interpreter -- shared declarations.
 *
 * Everything in this implementation is plain C11 plus the standard C/POSIX
 * libraries.  There is no embedded script engine, host document, or runtime
 * helper written in another language.
 */
#ifndef AYO_H
#define AYO_H

#define _POSIX_C_SOURCE 200809L

#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <math.h>
#include <setjmp.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include <wctype.h>

#define AYO_VERSION "1.0.0"

/* ------------------------------------------------------------------------- */
/* Small growable byte buffer and allocation helpers                         */
/* ------------------------------------------------------------------------- */

typedef struct Buf {
    char *data;
    size_t len;
    size_t cap;
} Buf;

void *xmalloc(size_t n);
void *xrealloc(void *p, size_t n);
char *xstrndup(const char *s, size_t n);
char *xstrdup(const char *s);

void buf_init(Buf *b);
void buf_free(Buf *b);
void buf_reserve(Buf *b, size_t extra);
void buf_append(Buf *b, const void *data, size_t n);
void buf_append_cstr(Buf *b, const char *s);
void buf_append_char(Buf *b, char c);
void buf_appendf(Buf *b, const char *fmt, ...);
void buf_append_codepoint(Buf *b, uint32_t cp);
char *buf_take(Buf *b, size_t *len);
void buf_clear(Buf *b);

/* ------------------------------------------------------------------------- */
/* UTF-8 helpers                                                             */
/* ------------------------------------------------------------------------- */

int utf8_decode(const char *s, size_t len, size_t *pos, uint32_t *cp);
int utf8_valid(const char *s, size_t len);
size_t utf8_count(const char *s, size_t len);
size_t utf8_count_prefix(const char *s, size_t nbytes);
size_t utf8_byte_offset(const char *s, size_t len, size_t char_index);
int utf8_is_space(uint32_t cp);
int utf8_is_ident_start(uint32_t cp);
int utf8_is_ident_continue(uint32_t cp);

/* ------------------------------------------------------------------------- */
/* Lexer                                                                     */
/* ------------------------------------------------------------------------- */

typedef enum {
    TOK_EOF = 0,
    TOK_IDENT,
    TOK_NUMBER,
    TOK_STRING,
    TOK_NEWLINE,
    TOK_SEMI,
    TOK_COMMA,
    TOK_COLON,
    TOK_LPAREN,
    TOK_RPAREN,
    TOK_LBRACKET,
    TOK_RBRACKET,
    TOK_LBRACE,
    TOK_RBRACE,
    TOK_PLUS,
    TOK_MINUS,
    TOK_STAR,
    TOK_STARSTAR,
    TOK_SLASH,
    TOK_PERCENT,
    TOK_CARET,
    TOK_AMP,
    TOK_AMPAMP,
    TOK_PIPE,
    TOK_PIPEPIPE,
    TOK_TILDE,
    TOK_BANG,
    TOK_EQEQ,
    TOK_NEQ,
    TOK_LT,
    TOK_LE,
    TOK_GT,
    TOK_GE,
    TOK_SHL,
    TOK_SHR,
    TOK_ASSIGN,
    TOK_ARROW,
    TOK_QUESTION
} TokType;

typedef struct Token {
    TokType type;
    int line;
    char *text;       /* decoded text for identifiers and strings; raw for numbers */
    size_t len;
    double number;    /* valid when type == TOK_NUMBER */
} Token;

typedef struct ParseError {
    int line;
    int incomplete;
    char message[512];
} ParseError;

/* Tokenise NUL-terminated UTF-8 source. Returns 0 on success. */
int lex_source(const char *source, Token **tokens, int *count, ParseError *err);
/* Parse a number using Ayo's numeric-literal rules. Returns 0 on success. */
int parse_number_text(const char *text, size_t len, double *out);

/* ------------------------------------------------------------------------- */
/* AST                                                                       */
/* ------------------------------------------------------------------------- */

typedef enum {
    EXPR_NUMBER,
    EXPR_STRING,
    EXPR_BOOL,
    EXPR_NIL,
    EXPR_VAR,
    EXPR_LIST,
    EXPR_UNARY,
    EXPR_BINARY,
    EXPR_CALL,
    EXPR_INDEX,
    EXPR_LAMBDA
} ExprKind;

typedef enum {
    UNARY_NEG,
    UNARY_NOT,
    UNARY_BITNOT
} UnaryOp;

typedef enum {
    BIN_ADD,
    BIN_SUB,
    BIN_MUL,
    BIN_DIV,
    BIN_MOD,
    BIN_POW,
    BIN_EQ,
    BIN_NE,
    BIN_LT,
    BIN_LE,
    BIN_GT,
    BIN_GE,
    BIN_AND,
    BIN_OR,
    BIN_BITAND,
    BIN_BITOR,
    BIN_BITXOR,
    BIN_SHL,
    BIN_SHR
} BinaryOp;

typedef struct Expr Expr;
typedef struct Stmt Stmt;
typedef struct FuncDef FuncDef;

typedef struct StmtList {
    Stmt **items;
    int count;
    int cap;
} StmtList;

struct Expr {
    ExprKind kind;
    int line;
    union {
        double number;
        struct {
            char *data;
            size_t len;
        } string;
        int boolean;
        char *name;
        struct {
            Expr **items;
            int count;
        } list;
        struct {
            UnaryOp op;
            Expr *inner;
        } unary;
        struct {
            BinaryOp op;
            Expr *left;
            Expr *right;
        } binary;
        struct {
            Expr *callee;
            Expr **args;
            int count;
        } call;
        struct {
            Expr *target;
            Expr *index;
        } index;
        struct {
            char *name;
            char **params;
            int nparams;
            StmtList body;
        } lambda;
    } as;
};

typedef enum {
    STMT_LET,
    STMT_ASSIGN,
    STMT_IF,
    STMT_WHILE,
    STMT_FOR,
    STMT_FUNCDEF,
    STMT_RETURN,
    STMT_BREAK,
    STMT_CONTINUE,
    STMT_EXPR,
    STMT_BLOCK
} StmtKind;

struct FuncDef {
    char *name;
    char **params;
    int nparams;
    StmtList body;
    int line;
};

struct Stmt {
    StmtKind kind;
    int line;
    union {
        struct {
            char *name;
            Expr *value;
            int mutable;
        } let;
        struct {
            Expr *target;
            Expr *value;
        } assign;
        struct {
            Expr *cond;
            StmtList then_body;
            StmtList else_body;
        } ifs;
        struct {
            Expr *cond;
            StmtList body;
        } while_stmt;
        struct {
            char *name;
            Expr *iter;
            StmtList body;
        } for_stmt;
        FuncDef *funcdef;
        Expr *return_value;       /* NULL for a bare return */
        Expr *expr;
        StmtList block;
    } as;
};

typedef struct Program {
    StmtList body;
} Program;

/* Returns NULL and fills err on a syntax error. */
Program *parse_source(const char *source, ParseError *err);

/* ------------------------------------------------------------------------- */
/* Runtime values                                                            */
/* ------------------------------------------------------------------------- */

typedef struct Value Value;
typedef struct List List;
typedef struct Dist Dist;
typedef struct Env Env;
typedef struct Binding Binding;
typedef struct UserFunc UserFunc;
typedef struct FuncSet FuncSet;
typedef struct Runtime Runtime;

typedef enum {
    V_NIL,
    V_BOOL,
    V_NUM,
    V_INT,
    V_STR,
    V_LIST,
    V_FUNC,
    V_BUILTIN,
    V_DIST
} ValueKind;

typedef struct Str {
    char *data;
    size_t len;
} Str;

struct List {
    size_t len;
    size_t cap;
    Value *items;
};

struct Value {
    ValueKind kind;
    union {
        int boolean;
        double number;
        int64_t integer;
        Str *string;
        List *list;
        FuncSet *func;
        int builtin;
        Dist *dist;
    } as;
};

struct Dist {
    size_t len;
    double *weights;
    Value *values;
};

struct UserFunc {
    char *name;
    char **params;
    int nparams;
    StmtList body;
    Env *closure;
    int line;
};

struct FuncSet {
    UserFunc **items;
    int count;
    int cap;
};

struct Binding {
    char *name;
    Value value;
    int mutable;
    Binding *next;
};

struct Env {
    Env *parent;
    Binding *head;
};

typedef enum {
    BI_PRINT = 0,
    BI_WRITE,
    BI_READFILE,
    BI_WRITEFILE,
    BI_LENGTH,
    BI_TYPE_OF,
    BI_STR,
    BI_NUM,
    BI_ABS,
    BI_MIN,
    BI_MAX,
    BI_SQRT,
    BI_FLOOR,
    BI_CEIL,
    BI_RANGE,
    BI_MAP,
    BI_FILTER,
    BI_REDUCE,
    BI_PUSH,
    BI_POP,
    BI_JOIN,
    BI_SPLIT,
    BI_UPPER,
    BI_LOWER,
    BI_TRIM,
    BI_SUBSTRING,
    BI_CONTAINS,
    BI_INDEX_OF,
    BI_REVERSE,
    BI_SUM,
    BI_AVG,
    BI_PROD,
    BI_CONCAT,
    BI_SIN,
    BI_COS,
    BI_EXP,
    BI_LOG,
    BI_FLIP,
    BI_DIE,
    BI_CHOOSE,
    BI_WEIGHTED,
    BI_SAMPLE,
    BI_EXPECT,
    BI_SEED,
    BI_COUNT
} BuiltinId;

/* ------------------------------------------------------------------------- */
/* Runtime API                                                               */
/* ------------------------------------------------------------------------- */

extern volatile int ayo_interrupted;

struct Runtime {
    Env *globals;
    uint64_t rng;
    long steps;
    long max_steps;
    int depth;
    int max_depth;
    int err_line;
    char err_msg[512];
    jmp_buf jmp;
    int jmp_active;
    int echo_expr;
};

Runtime *runtime_new(void);
void runtime_reset(Runtime *rt);
/* Catches parse/runtime errors with setjmp; 0 = success, 1 = error. */
int runtime_run_program(Runtime *rt, Program *program, int echo_expr);
void runtime_error(Runtime *rt, int line, const char *fmt, ...)
    __attribute__((noreturn, format(printf, 3, 4)));
void runtime_tick(Runtime *rt, int line);

Env *env_new(Env *parent);
Binding *env_local(Env *env, const char *name);
Binding *env_lookup(Env *env, const char *name);
Binding *env_define(Env *env, const char *name, Value value, int mutable);
Binding *env_assign(Runtime *rt, Env *env, const char *name, Value value, int line);

Value v_nil(void);
Value v_bool(int b);
Value v_num(double n);
Value v_int(int64_t n);
Value v_str(const char *s, size_t len);
Value v_cstr(const char *s);
Value v_list(List *l);
Value v_func(FuncSet *f);
Value v_builtin(BuiltinId id);
Value v_dist(Dist *d);

List *list_new(void);
void list_push(List *l, Value v);
void list_reserve(List *l, size_t need);
Dist *dist_new(size_t len);
void dist_set(Dist *d, size_t i, double weight, Value v);
FuncSet *funcset_new(void);
void funcset_add(FuncSet *set, UserFunc *f);
Str *str_new(const char *data, size_t len);

int value_truthy(Value v);
int value_equal(Value a, Value b);
int value_as_double(Value v, double *out);
int value_as_int(Value v, int64_t *out);
const char *value_type_name(Value v);
void value_format(Buf *b, Value v, int depth);
char *value_to_string(Value v, size_t *len);
void value_print(Value v);

Value *iterable_items(Runtime *rt, Value v, int line, int *count);
Value call_value(Runtime *rt, Value callee, Value *args, int nargs, int line, Env *env);
Value value_unary_op(Runtime *rt, UnaryOp op, Value v, int line);
Value value_binary_op(Runtime *rt, BinaryOp op, Value a, Value b, int line);
void builtins_install(Runtime *rt);
const char *builtin_name(BuiltinId id);
Value call_builtin(Runtime *rt, BuiltinId id, Value *args, int nargs, int line, Env *env);

/* Existing parser helper used by the `num` builtin. */
int value_number_parse(const char *s, size_t len, double *out);

#endif /* AYO_H */
