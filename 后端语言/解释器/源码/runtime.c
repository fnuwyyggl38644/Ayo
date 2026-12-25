#include "ayo.h"

volatile int ayo_interrupted = 0;

/* ------------------------------------------------------------------------- */
/* Constructors and containers                                               */
/* ------------------------------------------------------------------------- */

Value v_nil(void)
{
    Value v;
    memset(&v, 0, sizeof(v));
    v.kind = V_NIL;
    return v;
}

Value v_bool(int b)
{
    Value v = v_nil();
    v.kind = V_BOOL;
    v.as.boolean = b != 0;
    return v;
}

Value v_num(double n)
{
    Value v = v_nil();
    v.kind = V_NUM;
    v.as.number = n;
    return v;
}

Value v_int(int64_t n)
{
    Value v = v_nil();
    v.kind = V_INT;
    v.as.integer = n;
    return v;
}

Str *str_new(const char *data, size_t len)
{
    Str *s = xmalloc(sizeof(*s));
    s->data = xstrndup(data ? data : "", len);
    s->len = len;
    return s;
}

Value v_str(const char *s, size_t len)
{
    Value v = v_nil();
    v.kind = V_STR;
    v.as.string = str_new(s, len);
    return v;
}

Value v_cstr(const char *s)
{
    return v_str(s, strlen(s));
}

List *list_new(void)
{
    List *l = xmalloc(sizeof(*l));
    memset(l, 0, sizeof(*l));
    return l;
}

void list_reserve(List *l, size_t need)
{
    if (need <= l->cap) return;
    size_t cap = l->cap ? l->cap : 8;
    while (cap < need) {
        if (cap > SIZE_MAX / 2) {
            cap = need;
            break;
        }
        cap *= 2;
    }
    l->items = xrealloc(l->items, cap * sizeof(Value));
    l->cap = cap;
}

void list_push(List *l, Value v)
{
    list_reserve(l, l->len + 1);
    l->items[l->len++] = v;
}

Value v_list(List *l)
{
    Value v = v_nil();
    v.kind = V_LIST;
    v.as.list = l;
    return v;
}

Dist *dist_new(size_t len)
{
    Dist *d = xmalloc(sizeof(*d));
    d->len = len;
    d->weights = xmalloc(len ? len * sizeof(double) : sizeof(double));
    d->values = xmalloc(len ? len * sizeof(Value) : sizeof(Value));
    for (size_t i = 0; i < len; i++) {
        d->weights[i] = 0.0;
        d->values[i] = v_nil();
    }
    return d;
}

void dist_set(Dist *d, size_t i, double weight, Value v)
{
    d->weights[i] = weight;
    d->values[i] = v;
}

Value v_dist(Dist *d)
{
    Value v = v_nil();
    v.kind = V_DIST;
    v.as.dist = d;
    return v;
}

FuncSet *funcset_new(void)
{
    FuncSet *f = xmalloc(sizeof(*f));
    memset(f, 0, sizeof(*f));
    return f;
}

void funcset_add(FuncSet *set, UserFunc *f)
{
    if (set->count == set->cap) {
        set->cap = set->cap ? set->cap * 2 : 2;
        set->items = xrealloc(set->items, (size_t)set->cap * sizeof(UserFunc *));
    }
    set->items[set->count++] = f;
}

Value v_func(FuncSet *f)
{
    Value v = v_nil();
    v.kind = V_FUNC;
    v.as.func = f;
    return v;
}

Value v_builtin(BuiltinId id)
{
    Value v = v_nil();
    v.kind = V_BUILTIN;
    v.as.builtin = (int)id;
    return v;
}

/* ------------------------------------------------------------------------- */
/* Environments                                                              */
/* ------------------------------------------------------------------------- */

Env *env_new(Env *parent)
{
    Env *e = xmalloc(sizeof(*e));
    e->parent = parent;
    e->head = NULL;
    return e;
}

Binding *env_local(Env *env, const char *name)
{
    for (Binding *b = env->head; b; b = b->next) {
        if (strcmp(b->name, name) == 0) return b;
    }
    return NULL;
}

Binding *env_lookup(Env *env, const char *name)
{
    for (Env *e = env; e; e = e->parent) {
        Binding *b = env_local(e, name);
        if (b) return b;
    }
    return NULL;
}

Binding *env_define(Env *env, const char *name, Value value, int mutable)
{
    Binding *b = env_local(env, name);
    if (b) {
        b->value = value;
        b->mutable = mutable;
        return b;
    }
    b = xmalloc(sizeof(*b));
    b->name = xstrdup(name);
    b->value = value;
    b->mutable = mutable;
    b->next = env->head;
    env->head = b;
    return b;
}

Binding *env_assign(Runtime *rt, Env *env, const char *name, Value value, int line)
{
    for (Env *e = env; e; e = e->parent) {
        Binding *b = env_local(e, name);
        if (b) {
            if (!b->mutable) {
                runtime_error(rt, line, "cannot assign to immutable variable '%s'", name);
            }
            b->value = value;
            return b;
        }
    }
    runtime_error(rt, line, "assignment to undefined variable '%s'", name);
}

/* ------------------------------------------------------------------------- */
/* Runtime core                                                              */
/* ------------------------------------------------------------------------- */

Runtime *runtime_new(void)
{
    Runtime *rt = xmalloc(sizeof(*rt));
    memset(rt, 0, sizeof(*rt));
    rt->globals = env_new(NULL);
    rt->rng = UINT64_C(0x9E3779B97F4A7C15);
    rt->max_steps = 30000000L;
    rt->max_depth = 600;
    builtins_install(rt);
    return rt;
}

void runtime_reset(Runtime *rt)
{
    rt->globals = env_new(NULL);
    rt->rng = UINT64_C(0x9E3779B97F4A7C15);
    rt->steps = 0;
    rt->depth = 0;
    rt->err_line = 0;
    rt->err_msg[0] = '\0';
    rt->jmp_active = 0;
    rt->echo_expr = 0;
    builtins_install(rt);
}

void runtime_error(Runtime *rt, int line, const char *fmt, ...)
{
    rt->err_line = line;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(rt->err_msg, sizeof(rt->err_msg), fmt, ap);
    va_end(ap);
    if (rt->jmp_active) longjmp(rt->jmp, 1);
    fprintf(stderr, "Ayo error [line %d]: %s\n", line, rt->err_msg);
    exit(1);
}

void runtime_tick(Runtime *rt, int line)
{
    rt->steps++;
    if (rt->steps > rt->max_steps) {
        runtime_error(rt, line, "execution step limit exceeded");
    }
    if (ayo_interrupted) {
        ayo_interrupted = 0;
        runtime_error(rt, line, "interrupted");
    }
}

/* ------------------------------------------------------------------------- */
/* Value inspection and formatting                                           */
/* ------------------------------------------------------------------------- */

const char *value_type_name(Value v)
{
    switch (v.kind) {
    case V_NIL: return "nil";
    case V_BOOL: return "bool";
    case V_NUM: return "num";
    case V_INT: return "int";
    case V_STR: return "str";
    case V_LIST: return "list";
    case V_FUNC: return "fn";
    case V_BUILTIN: return "fn";
    case V_DIST: return "dist";
    }
    return "?";
}

int value_truthy(Value v)
{
    switch (v.kind) {
    case V_NIL: return 0;
    case V_BOOL: return v.as.boolean;
    case V_NUM: return v.as.number != 0.0;
    case V_INT: return v.as.integer != 0;
    case V_STR: return v.as.string->len != 0;
    case V_LIST: return v.as.list->len != 0;
    default: return 1;
    }
}

int value_as_double(Value v, double *out)
{
    if (v.kind == V_NUM) {
        *out = v.as.number;
        return 1;
    }
    if (v.kind == V_INT) {
        *out = (double)v.as.integer;
        return 1;
    }
    return 0;
}

int value_as_int(Value v, int64_t *out)
{
    if (v.kind == V_INT) {
        *out = v.as.integer;
        return 1;
    }
    if (v.kind == V_NUM) {
        double n = v.as.number;
        if (isfinite(n) && trunc(n) == n) {
            /* Match Rust's saturating float-to-integer cast: the literal
               2^63 therefore denotes INT64_MAX instead of being rejected. */
            if (n >= 9223372036854775808.0) *out = INT64_MAX;
            else if (n <= -9223372036854775808.0) *out = INT64_MIN;
            else *out = (int64_t)n;
            return 1;
        }
    }
    return 0;
}

static int value_equal_depth(Value a, Value b, int depth)
{
    if (depth > 100) return 0;
    if ((a.kind == V_NUM || a.kind == V_INT) &&
        (b.kind == V_NUM || b.kind == V_INT)) {
        double x, y;
        value_as_double(a, &x);
        value_as_double(b, &y);
        return x == y;
    }
    if (a.kind != b.kind) return 0;
    switch (a.kind) {
    case V_NIL: return 1;
    case V_BOOL: return a.as.boolean == b.as.boolean;
    case V_STR:
        return a.as.string->len == b.as.string->len &&
               memcmp(a.as.string->data, b.as.string->data, a.as.string->len) == 0;
    case V_LIST: {
        if (a.as.list == b.as.list) return 1;
        List *x = a.as.list, *y = b.as.list;
        if (x->len != y->len) return 0;
        for (size_t i = 0; i < x->len; i++) {
            if (!value_equal_depth(x->items[i], y->items[i], depth + 1)) return 0;
        }
        return 1;
    }
    default:
        return 0;
    }
}

int value_equal(Value a, Value b)
{
    return value_equal_depth(a, b, 0);
}

static void format_num_into(Buf *b, double n)
{
    if (isnan(n)) {
        buf_append_cstr(b, "NaN");
        return;
    }
    if (isinf(n)) {
        buf_append_cstr(b, n > 0 ? "inf" : "-inf");
        return;
    }
    if (n == 0.0) {
        buf_append_char(b, '0');
        return;
    }
    if (trunc(n) == n && fabs(n) < 1e15) {
        buf_appendf(b, "%lld", (long long)n);
        return;
    }
    int need = snprintf(NULL, 0, "%.10f", n);
    if (need < 0) {
        buf_append_cstr(b, "NaN");
        return;
    }
    char *tmp = xmalloc((size_t)need + 1);
    snprintf(tmp, (size_t)need + 1, "%.10f", n);
    size_t len = (size_t)need;
    while (len > 0 && tmp[len - 1] == '0') len--;
    if (len > 0 && tmp[len - 1] == '.') len--;
    buf_append(b, tmp, len);
    free(tmp);
}

static void value_format_depth(Buf *b, Value v, int depth)
{
    if (depth > 40) {
        buf_append_cstr(b, "...");
        return;
    }
    switch (v.kind) {
    case V_NIL: buf_append_cstr(b, "kosi"); break;
    case V_BOOL: buf_append_cstr(b, v.as.boolean ? "ooto" : "iro"); break;
    case V_NUM: format_num_into(b, v.as.number); break;
    case V_INT: buf_appendf(b, "%" PRId64, v.as.integer); break;
    case V_STR: buf_append(b, v.as.string->data, v.as.string->len); break;
    case V_LIST: {
        List *l = v.as.list;
        buf_append_char(b, '[');
        for (size_t i = 0; i < l->len; i++) {
            if (i) buf_append_cstr(b, ", ");
            value_format_depth(b, l->items[i], depth + 1);
        }
        buf_append_char(b, ']');
        break;
    }
    case V_FUNC: buf_append_cstr(b, "<function>"); break;
    case V_BUILTIN:
        buf_appendf(b, "<builtin %s>", builtin_name((BuiltinId)v.as.builtin));
        break;
    case V_DIST: {
        Dist *d = v.as.dist;
        buf_append_cstr(b, "<dist");
        for (size_t i = 0; i < d->len; i++) {
            buf_append_char(b, ' ');
            format_num_into(b, d->weights[i]);
            buf_append_char(b, ':');
            value_format_depth(b, d->values[i], depth + 1);
        }
        buf_append_char(b, '>');
        break;
    }
    }
}

void value_format(Buf *b, Value v, int depth)
{
    value_format_depth(b, v, depth);
}

char *value_to_string(Value v, size_t *len)
{
    Buf b;
    buf_init(&b);
    value_format_depth(&b, v, 0);
    return buf_take(&b, len);
}

void value_print(Value v)
{
    Buf b;
    buf_init(&b);
    value_format_depth(&b, v, 0);
    if (b.len) fwrite(b.data, 1, b.len, stdout);
    buf_free(&b);
}

/* ------------------------------------------------------------------------- */
/* Numeric operations, comparisons and distribution lifting                  */
/* ------------------------------------------------------------------------- */

static const char *op_text(BinaryOp op)
{
    switch (op) {
    case BIN_ADD: return "+";
    case BIN_SUB: return "-";
    case BIN_MUL: return "*";
    case BIN_DIV: return "/";
    case BIN_MOD: return "%";
    case BIN_POW: return "**";
    case BIN_EQ: return "==";
    case BIN_NE: return "!=";
    case BIN_LT: return "<";
    case BIN_LE: return "<=";
    case BIN_GT: return ">";
    case BIN_GE: return ">=";
    case BIN_AND: return "and";
    case BIN_OR: return "or";
    case BIN_BITAND: return "&";
    case BIN_BITOR: return "|";
    case BIN_BITXOR: return "^";
    case BIN_SHL: return "<<";
    case BIN_SHR: return ">>";
    }
    return "?";
}

static int cmp_bytes(const char *a, size_t na, const char *b, size_t nb)
{
    size_t n = na < nb ? na : nb;
    int c = n ? memcmp(a, b, n) : 0;
    if (c) return c < 0 ? -1 : 1;
    if (na < nb) return -1;
    if (na > nb) return 1;
    return 0;
}

static uint64_t wrap_add(int64_t x, int64_t y)
{
    return (uint64_t)x + (uint64_t)y;
}

static uint64_t wrap_sub(int64_t x, int64_t y)
{
    return (uint64_t)x - (uint64_t)y;
}

static uint64_t wrap_mul(int64_t x, int64_t y)
{
    return (uint64_t)x * (uint64_t)y;
}

static Value int_arithmetic(Runtime *rt, BinaryOp op, int64_t x, int64_t y, int line)
{
    switch (op) {
    case BIN_ADD: return v_int((int64_t)wrap_add(x, y));
    case BIN_SUB: return v_int((int64_t)wrap_sub(x, y));
    case BIN_MUL: return v_int((int64_t)wrap_mul(x, y));
    case BIN_DIV:
        if (y == 0) runtime_error(rt, line, "division by zero");
        if (x == INT64_MIN && y == -1) return v_int(INT64_MIN);
        return v_int(x / y);
    case BIN_MOD:
        if (y == 0) runtime_error(rt, line, "division by zero");
        if (x == INT64_MIN && y == -1) return v_int(0);
        return v_int(x % y);
    case BIN_POW: {
        if (y < 0) runtime_error(rt, line, "negative exponent for integer power");
        uint64_t result = 1, base = (uint64_t)x, exp = (uint64_t)y;
        while (exp) {
            if (exp & 1) result = wrap_mul((int64_t)result, (int64_t)base);
            base = wrap_mul((int64_t)base, (int64_t)base);
            exp >>= 1;
        }
        return v_int((int64_t)result);
    }
    default:
        return v_nil();
    }
}

static Value arithmetic(Runtime *rt, BinaryOp op, Value a, Value b, int line)
{
    int an = a.kind == V_NUM || a.kind == V_INT;
    int bn = b.kind == V_NUM || b.kind == V_INT;
    if (!an) {
        runtime_error(rt, line, "operator '%s' is not defined for %s", op_text(op),
                      value_type_name(a));
    }
    if (!bn) {
        runtime_error(rt, line, "operator '%s' is not defined for %s", op_text(op),
                      value_type_name(b));
    }
    if (a.kind == V_INT && b.kind == V_INT) {
        return int_arithmetic(rt, op, a.as.integer, b.as.integer, line);
    }
    double x, y;
    value_as_double(a, &x);
    value_as_double(b, &y);
    double r = 0.0;
    switch (op) {
    case BIN_ADD: r = x + y; break;
    case BIN_SUB: r = x - y; break;
    case BIN_MUL: r = x * y; break;
    case BIN_DIV:
        if (y == 0.0) runtime_error(rt, line, "division by zero");
        r = x / y;
        break;
    case BIN_MOD:
        if (y == 0.0) runtime_error(rt, line, "division by zero");
        r = fmod(x, y);
        break;
    case BIN_POW: r = pow(x, y); break;
    default: r = 0.0; break;
    }
    return v_num(r);
}

static Value lift_dist(Runtime *rt, BinaryOp op, Value a, Value b, int line)
{
    size_t na = a.kind == V_DIST ? a.as.dist->len : 1;
    size_t nb = b.kind == V_DIST ? b.as.dist->len : 1;
    if (na == 0 || nb == 0) {
        return v_dist(dist_new(0));
    }
    Dist *out = dist_new(na * nb);
    size_t k = 0;
    for (size_t i = 0; i < na; i++) {
        double wa = 1.0;
        Value va = a;
        if (a.kind == V_DIST) {
            wa = a.as.dist->weights[i];
            va = a.as.dist->values[i];
        }
        for (size_t j = 0; j < nb; j++) {
            double wb = 1.0;
            Value vb = b;
            if (b.kind == V_DIST) {
                wb = b.as.dist->weights[j];
                vb = b.as.dist->values[j];
            }
            if (va.kind == V_DIST || vb.kind == V_DIST) {
                runtime_error(rt, line, "nested distributions are not supported");
            }
            Value r = value_binary_op(rt, op, va, vb, line);
            dist_set(out, k++, wa * wb, r);
        }
    }
    return v_dist(out);
}

Value value_unary_op(Runtime *rt, UnaryOp op, Value v, int line)
{
    switch (op) {
    case UNARY_NOT:
        return v_bool(!value_truthy(v));
    case UNARY_NEG:
        if (v.kind == V_NUM) return v_num(-v.as.number);
        if (v.kind == V_INT) {
            uint64_t u = 0ULL - (uint64_t)v.as.integer;
            return v_int((int64_t)u);
        }
        if (v.kind == V_DIST) {
            Dist *d = v.as.dist;
            Dist *out = dist_new(d->len);
            for (size_t i = 0; i < d->len; i++) {
                if (d->values[i].kind == V_DIST) {
                    runtime_error(rt, line, "nested distributions are not supported");
                }
                dist_set(out, i, d->weights[i],
                         value_unary_op(rt, UNARY_NEG, d->values[i], line));
            }
            return v_dist(out);
        }
        runtime_error(rt, line, "unary '-' is not defined for %s",
                      value_type_name(v));
    case UNARY_BITNOT: {
        int64_t n;
        if (!value_as_int(v, &n)) {
            runtime_error(rt, line, "'~' expects an integer");
        }
        return v_int(~n);
    }
    }
    return v_nil();
}

Value value_binary_op(Runtime *rt, BinaryOp op, Value a, Value b, int line)
{
    if (op == BIN_EQ) return v_bool(value_equal(a, b));
    if (op == BIN_NE) return v_bool(!value_equal(a, b));

    if (a.kind == V_DIST || b.kind == V_DIST) {
        return lift_dist(rt, op, a, b, line);
    }

    if (op == BIN_ADD) {
        if (a.kind == V_STR && b.kind == V_STR) {
            Buf buf;
            buf_init(&buf);
            buf_append(&buf, a.as.string->data, a.as.string->len);
            buf_append(&buf, b.as.string->data, b.as.string->len);
            size_t n;
            char *s = buf_take(&buf, &n);
            Value r = v_str(s, n);
            free(s);
            return r;
        }
        if (a.kind == V_LIST && b.kind == V_LIST) {
            List *out = list_new();
            list_reserve(out, a.as.list->len + b.as.list->len);
            for (size_t i = 0; i < a.as.list->len; i++)
                list_push(out, a.as.list->items[i]);
            for (size_t i = 0; i < b.as.list->len; i++)
                list_push(out, b.as.list->items[i]);
            return v_list(out);
        }
    }

    switch (op) {
    case BIN_ADD:
    case BIN_SUB:
    case BIN_MUL:
    case BIN_DIV:
    case BIN_MOD:
    case BIN_POW:
        return arithmetic(rt, op, a, b, line);
    case BIN_LT:
    case BIN_LE:
    case BIN_GT:
    case BIN_GE: {
        int ord;
        if (a.kind == V_STR && b.kind == V_STR) {
            ord = cmp_bytes(a.as.string->data, a.as.string->len,
                            b.as.string->data, b.as.string->len);
        } else if (a.kind == V_BOOL && b.kind == V_BOOL) {
            ord = (a.as.boolean > b.as.boolean) - (a.as.boolean < b.as.boolean);
        } else {
            double x, y;
            if (!value_as_double(a, &x) || !value_as_double(b, &y)) {
                runtime_error(rt, line, "cannot compare %s and %s with '%s'",
                              value_type_name(a), value_type_name(b), op_text(op));
            }
            if (isnan(x) || isnan(y)) {
                runtime_error(rt, line, "cannot compare %s and %s with '%s'",
                              value_type_name(a), value_type_name(b), op_text(op));
            }
            ord = (x > y) - (x < y);
        }
        return v_bool(op == BIN_LT ? ord < 0 : op == BIN_LE ? ord <= 0 :
                       op == BIN_GT ? ord > 0 : ord >= 0);
    }
    case BIN_BITAND:
    case BIN_BITOR:
    case BIN_BITXOR:
    case BIN_SHL:
    case BIN_SHR: {
        int64_t x, y;
        if (!value_as_int(a, &x) || !value_as_int(b, &y)) {
            runtime_error(rt, line, "bitwise operator expects integer");
        }
        if (op == BIN_BITAND) return v_int(x & y);
        if (op == BIN_BITOR) return v_int(x | y);
        if (op == BIN_BITXOR) return v_int(x ^ y);
        if (y < 0 || y >= 64) runtime_error(rt, line, "invalid shift amount");
        if (op == BIN_SHL) {
            /* Rust's wrapping_shl masks the shift count, but Ayo rejects out-of-range shifts. */
            return v_int((int64_t)((uint64_t)x << (unsigned)y));
        }
        int64_t r;
        if (x >= 0) r = (int64_t)((uint64_t)x >> (unsigned)y);
        else r = (int64_t)(~((~(uint64_t)x) >> (unsigned)y));
        return v_int(r);
    }
    case BIN_AND:
        return v_bool(value_truthy(a) && value_truthy(b));
    case BIN_OR:
        return v_bool(value_truthy(a) || value_truthy(b));
    case BIN_EQ:
    case BIN_NE:
        break;
    }
    return v_nil();
}

/* ------------------------------------------------------------------------- */
/* Indexing and iteration                                                    */
/* ------------------------------------------------------------------------- */

static Value get_index(Runtime *rt, Value target, Value idx, int line)
{
    int64_t i;
    if (!value_as_int(idx, &i)) {
        runtime_error(rt, line, "index must be an integer, got %s",
                      value_type_name(idx));
    }
    if (target.kind == V_LIST) {
        List *l = target.as.list;
        int64_t len = (int64_t)l->len;
        int64_t real = i < 0 ? len + i : i;
        if (real < 0 || real >= len) {
            runtime_error(rt, line, "index %" PRId64
                          " out of range for list of length %" PRId64, i, len);
        }
        return l->items[(size_t)real];
    }
    if (target.kind == V_STR) {
        Str *s = target.as.string;
        int64_t len = (int64_t)utf8_count(s->data, s->len);
        int64_t real = i < 0 ? len + i : i;
        if (real < 0 || real >= len) {
            runtime_error(rt, line, "index %" PRId64
                          " out of range for string of length %" PRId64, i, len);
        }
        size_t off = utf8_byte_offset(s->data, s->len, (size_t)real);
        size_t next = off;
        uint32_t cp;
        utf8_decode(s->data, s->len, &next, &cp);
        return v_str(s->data + off, next - off);
    }
    runtime_error(rt, line, "cannot index a value of type %s",
                  value_type_name(target));
}

static void set_index(Runtime *rt, Value target, Value idx, Value value, int line)
{
    if (target.kind != V_LIST) {
        runtime_error(rt, line, "cannot assign an index of a %s",
                      value_type_name(target));
    }
    int64_t i;
    if (!value_as_int(idx, &i)) {
        runtime_error(rt, line, "index must be an integer, got %s",
                      value_type_name(idx));
    }
    List *l = target.as.list;
    int64_t len = (int64_t)l->len;
    int64_t real = i < 0 ? len + i : i;
    if (real < 0 || real >= len) {
        runtime_error(rt, line, "index %" PRId64
                      " out of range for list of length %" PRId64, i, len);
    }
    l->items[(size_t)real] = value;
}

Value *iterable_items(Runtime *rt, Value v, int line, int *count)
{
    if (v.kind == V_LIST) {
        List *l = v.as.list;
        *count = (int)l->len;
        if (l->len == 0) return NULL;
        Value *items = xmalloc(l->len * sizeof(Value));
        memcpy(items, l->items, l->len * sizeof(Value));
        return items;
    }
    if (v.kind == V_STR) {
        Str *s = v.as.string;
        size_t n = utf8_count(s->data, s->len);
        *count = (int)n;
        if (n == 0) return NULL;
        Value *items = xmalloc(n * sizeof(Value));
        size_t i = 0, k = 0;
        while (i < s->len) {
            size_t start = i;
            uint32_t cp;
            if (!utf8_decode(s->data, s->len, &i, &cp)) i++;
            items[k++] = v_str(s->data + start, i - start);
        }
        return items;
    }
    runtime_error(rt, line, "value of type %s is not iterable",
                  value_type_name(v));
}

/* ------------------------------------------------------------------------- */
/* AST execution                                                             */
/* ------------------------------------------------------------------------- */

typedef enum {
    FLOW_NORMAL,
    FLOW_RETURN,
    FLOW_BREAK,
    FLOW_CONTINUE
} Flow;

static Value eval_expr(Runtime *rt, Expr *expr, Env *env);
static Flow exec_stmt(Runtime *rt, Stmt *stmt, Env *env, Value *return_value);

static Value eval_expr(Runtime *rt, Expr *expr, Env *env)
{
    runtime_tick(rt, expr->line);
    switch (expr->kind) {
    case EXPR_NUMBER: return v_num(expr->as.number);
    case EXPR_STRING: return v_str(expr->as.string.data, expr->as.string.len);
    case EXPR_BOOL: return v_bool(expr->as.boolean);
    case EXPR_NIL: return v_nil();
    case EXPR_VAR: {
        Binding *b = env_lookup(env, expr->as.name);
        if (!b) {
            runtime_error(rt, expr->line, "undefined variable '%s'", expr->as.name);
        }
        return b->value;
    }
    case EXPR_LIST: {
        List *l = list_new();
        for (int i = 0; i < expr->as.list.count; i++) {
            list_push(l, eval_expr(rt, expr->as.list.items[i], env));
        }
        return v_list(l);
    }
    case EXPR_UNARY: {
        Value v = eval_expr(rt, expr->as.unary.inner, env);
        return value_unary_op(rt, expr->as.unary.op, v, expr->line);
    }
    case EXPR_BINARY: {
        BinaryOp op = expr->as.binary.op;
        if (op == BIN_AND) {
            Value l = eval_expr(rt, expr->as.binary.left, env);
            if (!value_truthy(l)) return v_bool(0);
            Value r = eval_expr(rt, expr->as.binary.right, env);
            return v_bool(value_truthy(r));
        }
        if (op == BIN_OR) {
            Value l = eval_expr(rt, expr->as.binary.left, env);
            if (value_truthy(l)) return v_bool(1);
            Value r = eval_expr(rt, expr->as.binary.right, env);
            return v_bool(value_truthy(r));
        }
        Value l = eval_expr(rt, expr->as.binary.left, env);
        Value r = eval_expr(rt, expr->as.binary.right, env);
        return value_binary_op(rt, op, l, r, expr->line);
    }
    case EXPR_CALL: {
        Value callee = eval_expr(rt, expr->as.call.callee, env);
        int n = expr->as.call.count;
        Value *args = n ? xmalloc((size_t)n * sizeof(Value)) : NULL;
        for (int i = 0; i < n; i++) {
            args[i] = eval_expr(rt, expr->as.call.args[i], env);
        }
        Value r = call_value(rt, callee, args, n, expr->line, env);
        free(args);
        return r;
    }
    case EXPR_INDEX: {
        Value target = eval_expr(rt, expr->as.index.target, env);
        Value idx = eval_expr(rt, expr->as.index.index, env);
        return get_index(rt, target, idx, expr->line);
    }
    case EXPR_LAMBDA: {
        UserFunc *f = xmalloc(sizeof(*f));
        memset(f, 0, sizeof(*f));
        f->name = xstrdup("<lambda>");
        f->params = expr->as.lambda.params;
        f->nparams = expr->as.lambda.nparams;
        f->body = expr->as.lambda.body;
        f->closure = env;
        f->line = expr->line;
        FuncSet *set = funcset_new();
        funcset_add(set, f);
        return v_func(set);
    }
    }
    return v_nil();
}

static Flow exec_list(Runtime *rt, StmtList *list, Env *env, Value *return_value)
{
    for (int i = 0; i < list->count; i++) {
        Stmt *s = list->items[i];
        runtime_tick(rt, s->line);
        Flow f = exec_stmt(rt, s, env, return_value);
        if (f != FLOW_NORMAL) return f;
    }
    return FLOW_NORMAL;
}

static void register_function(Runtime *rt, Env *env, FuncDef *def)
{
    UserFunc *f = xmalloc(sizeof(*f));
    memset(f, 0, sizeof(*f));
    f->name = def->name;
    f->params = def->params;
    f->nparams = def->nparams;
    f->body = def->body;
    f->closure = env;
    f->line = def->line;
    Binding *existing = env_local(env, def->name);
    if (!existing) {
        FuncSet *set = funcset_new();
        funcset_add(set, f);
        env_define(env, def->name, v_func(set), 0);
    } else if (existing->value.kind == V_FUNC) {
        funcset_add(existing->value.as.func, f);
    } else if (existing->value.kind == V_BUILTIN) {
        runtime_error(rt, def->line,
                      "'%s' is already defined as a non-function", def->name);
    } else {
        runtime_error(rt, def->line,
                      "'%s' is already defined as a non-function", def->name);
    }
}

static Flow exec_stmt(Runtime *rt, Stmt *stmt, Env *env, Value *return_value)
{
    switch (stmt->kind) {
    case STMT_LET: {
        Value v = eval_expr(rt, stmt->as.let.value, env);
        env_define(env, stmt->as.let.name, v, stmt->as.let.mutable);
        return FLOW_NORMAL;
    }
    case STMT_ASSIGN: {
        Expr *target = stmt->as.assign.target;
        if (target->kind == EXPR_VAR) {
            Value v = eval_expr(rt, stmt->as.assign.value, env);
            env_assign(rt, env, target->as.name, v, stmt->line);
        } else if (target->kind == EXPR_INDEX) {
            Value container = eval_expr(rt, target->as.index.target, env);
            Value idx = eval_expr(rt, target->as.index.index, env);
            Value v = eval_expr(rt, stmt->as.assign.value, env);
            set_index(rt, container, idx, v, stmt->line);
        }
        return FLOW_NORMAL;
    }
    case STMT_IF: {
        Value c = eval_expr(rt, stmt->as.ifs.cond, env);
        if (value_truthy(c)) {
            return exec_list(rt, &stmt->as.ifs.then_body, env, return_value);
        }
        return exec_list(rt, &stmt->as.ifs.else_body, env, return_value);
    }
    case STMT_WHILE: {
        for (;;) {
            runtime_tick(rt, stmt->line);
            Value c = eval_expr(rt, stmt->as.while_stmt.cond, env);
            if (!value_truthy(c)) break;
            Flow f = exec_list(rt, &stmt->as.while_stmt.body, env, return_value);
            if (f == FLOW_BREAK) break;
            if (f == FLOW_RETURN) return f;
            if (f == FLOW_CONTINUE || f == FLOW_NORMAL) continue;
        }
        return FLOW_NORMAL;
    }
    case STMT_FOR: {
        Value it = eval_expr(rt, stmt->as.for_stmt.iter, env);
        int count = 0;
        Value *items = iterable_items(rt, it, stmt->line, &count);
        for (int i = 0; i < count; i++) {
            env_define(env, stmt->as.for_stmt.name, items[i], 1);
            Flow f = exec_list(rt, &stmt->as.for_stmt.body, env, return_value);
            if (f == FLOW_BREAK) break;
            if (f == FLOW_RETURN) {
                free(items);
                return f;
            }
            if (f == FLOW_CONTINUE) continue;
        }
        free(items);
        return FLOW_NORMAL;
    }
    case STMT_FUNCDEF:
        register_function(rt, env, stmt->as.funcdef);
        return FLOW_NORMAL;
    case STMT_RETURN:
        if (stmt->as.return_value) {
            *return_value = eval_expr(rt, stmt->as.return_value, env);
        } else {
            *return_value = v_nil();
        }
        return FLOW_RETURN;
    case STMT_BREAK:
        return FLOW_BREAK;
    case STMT_CONTINUE:
        return FLOW_CONTINUE;
    case STMT_EXPR:
        (void)eval_expr(rt, stmt->as.expr, env);
        return FLOW_NORMAL;
    case STMT_BLOCK:
        return exec_list(rt, &stmt->as.block, env, return_value);
    }
    return FLOW_NORMAL;
}

/* ------------------------------------------------------------------------- */
/* Function calls                                                            */
/* ------------------------------------------------------------------------- */

static Value call_user(Runtime *rt, UserFunc *f, Value *args, int nargs, int line)
{
    (void)nargs;
    if (rt->depth >= rt->max_depth) {
        runtime_error(rt, line, "maximum recursion depth exceeded");
    }
    rt->depth++;
    Env *local = env_new(f->closure);
    for (int i = 0; i < f->nparams; i++) {
        env_define(local, f->params[i], args[i], 1);
    }
    Value result = v_nil();
    Flow flow = exec_list(rt, &f->body, local, &result);
    rt->depth--;
    if (flow == FLOW_BREAK) {
        runtime_error(rt, f->line, "break outside of a loop");
    }
    if (flow == FLOW_CONTINUE) {
        runtime_error(rt, f->line, "continue outside of a loop");
    }
    return flow == FLOW_RETURN ? result : v_nil();
}

Value call_value(Runtime *rt, Value callee, Value *args, int nargs, int line, Env *env)
{
    if (callee.kind == V_BUILTIN) {
        return call_builtin(rt, (BuiltinId)callee.as.builtin, args, nargs, line, env);
    }
    if (callee.kind == V_FUNC) {
        FuncSet *set = callee.as.func;
        for (int i = set->count - 1; i >= 0; i--) {
            if (set->items[i]->nparams == nargs) {
                return call_user(rt, set->items[i], args, nargs, line);
            }
        }
        runtime_error(rt, line, "no function accepts %d argument(s)", nargs);
    }
    runtime_error(rt, line, "value of type %s is not callable",
                  value_type_name(callee));
}

/* ------------------------------------------------------------------------- */
/* Top-level program execution                                               */
/* ------------------------------------------------------------------------- */

static void run_program_inner(Runtime *rt, Program *program)
{
    for (int i = 0; i < program->body.count; i++) {
        Stmt *s = program->body.items[i];
        if (s->kind == STMT_FUNCDEF) {
            register_function(rt, rt->globals, s->as.funcdef);
        }
    }
    Value ret = v_nil();
    for (int i = 0; i < program->body.count; i++) {
        Stmt *s = program->body.items[i];
        runtime_tick(rt, s->line);
        if (s->kind == STMT_FUNCDEF) continue;
        if (s->kind == STMT_EXPR) {
            Value v = eval_expr(rt, s->as.expr, rt->globals);
            if (rt->echo_expr && v.kind != V_NIL) {
                value_print(v);
                fputc('\n', stdout);
            }
            continue;
        }
        Flow f = exec_stmt(rt, s, rt->globals, &ret);
        if (f == FLOW_RETURN) {
            runtime_error(rt, s->line, "return outside of a function");
        }
        if (f == FLOW_BREAK) {
            runtime_error(rt, s->line, "break outside of a loop");
        }
        if (f == FLOW_CONTINUE) {
            runtime_error(rt, s->line, "continue outside of a loop");
        }
    }
}

int runtime_run_program(Runtime *rt, Program *program, int echo_expr)
{
    rt->echo_expr = echo_expr;
    rt->steps = 0;
    rt->depth = 0;
    rt->err_msg[0] = '\0';
    if (setjmp(rt->jmp) != 0) {
        rt->jmp_active = 0;
        rt->steps = 0;
        rt->depth = 0;
        return 1;
    }
    rt->jmp_active = 1;
    run_program_inner(rt, program);
    rt->jmp_active = 0;
    return 0;
}
