#include "ayo.h"

/* ------------------------------------------------------------------------- */
/* Builtin registration                                                      */
/* ------------------------------------------------------------------------- */

static const char *const BUILTIN_NAMES[BI_COUNT] = {
    [BI_PRINT] = "print",
    [BI_WRITE] = "write",
    [BI_READFILE] = "readfile",
    [BI_WRITEFILE] = "writefile",
    [BI_LENGTH] = "length",
    [BI_TYPE_OF] = "type_of",
    [BI_STR] = "str",
    [BI_NUM] = "num",
    [BI_ABS] = "abs",
    [BI_MIN] = "min",
    [BI_MAX] = "max",
    [BI_SQRT] = "sqrt",
    [BI_FLOOR] = "floor",
    [BI_CEIL] = "ceil",
    [BI_RANGE] = "range",
    [BI_MAP] = "map",
    [BI_FILTER] = "filter",
    [BI_REDUCE] = "reduce",
    [BI_PUSH] = "push",
    [BI_POP] = "pop",
    [BI_JOIN] = "join",
    [BI_SPLIT] = "split",
    [BI_UPPER] = "upper",
    [BI_LOWER] = "lower",
    [BI_TRIM] = "trim",
    [BI_SUBSTRING] = "substring",
    [BI_CONTAINS] = "contains",
    [BI_INDEX_OF] = "index_of",
    [BI_REVERSE] = "reverse",
    [BI_SUM] = "sum",
    [BI_AVG] = "avg",
    [BI_PROD] = "prod",
    [BI_CONCAT] = "concat",
    [BI_SIN] = "sin",
    [BI_COS] = "cos",
    [BI_EXP] = "exp",
    [BI_LOG] = "log",
    [BI_FLIP] = "flip",
    [BI_DIE] = "die",
    [BI_CHOOSE] = "choose",
    [BI_WEIGHTED] = "weighted",
    [BI_SAMPLE] = "sample",
    [BI_EXPECT] = "expect",
    [BI_SEED] = "seed",
};

const char *builtin_name(BuiltinId id)
{
    if ((int)id < 0 || id >= BI_COUNT) return "?";
    return BUILTIN_NAMES[id];
}

void builtins_install(Runtime *rt)
{
    for (int i = 0; i < BI_COUNT; i++) {
        env_define(rt->globals, BUILTIN_NAMES[i], v_builtin((BuiltinId)i), 0);
    }
    /* Yorùbá aliases. They are ordinary immutable bindings in the global
       environment, just like the canonical builtin names. */
    env_define(rt->globals, "tẹjade", v_builtin(BI_PRINT), 0);
    env_define(rt->globals, "ka", v_builtin(BI_READFILE), 0);
    env_define(rt->globals, "gigun", v_builtin(BI_LENGTH), 0);
    env_define(rt->globals, "iwọn", v_builtin(BI_RANGE), 0);
}

/* ------------------------------------------------------------------------- */
/* Helpers                                                                   */
/* ------------------------------------------------------------------------- */

static void need_arity(Runtime *rt, BuiltinId id, int got, int min, int max, int line)
{
    if (got < min || got > max) {
        runtime_error(rt, line, "builtin '%s' expects %d..%d argument(s), got %d",
                      builtin_name(id), min, max, got);
    }
}

static Str *need_string(Runtime *rt, Value v, int line, const char *what)
{
    if (v.kind != V_STR) {
        runtime_error(rt, line, "%s must be a string, got %s", what,
                      value_type_name(v));
    }
    return v.as.string;
}

static int64_t need_int(Runtime *rt, Value v, int line, const char *what)
{
    int64_t n;
    if (!value_as_int(v, &n)) {
        runtime_error(rt, line, "%s must be an integer, got %s", what,
                      value_type_name(v));
    }
    return n;
}

static Value string_from_buf(Buf *b)
{
    size_t n;
    char *s = buf_take(b, &n);
    Value v = v_str(s, n);
    free(s);
    return v;
}

static const char *search_mem(const char *hay, size_t hn, const char *needle,
                              size_t nn, size_t from, size_t *at)
{
    if (nn == 0) {
        *at = from <= hn ? from : hn;
        return hay + *at;
    }
    if (nn > hn || from > hn - nn) return NULL;
    for (size_t i = from; i + nn <= hn; i++) {
        if (hay[i] == needle[0] && memcmp(hay + i, needle, nn) == 0) {
            *at = i;
            return hay + i;
        }
    }
    return NULL;
}

static int64_t wrapping_abs64(int64_t x)
{
    if (x >= 0) return x;
    return (int64_t)(0ULL - (uint64_t)x);
}

static uint64_t rng_next(Runtime *rt)
{
    uint64_t x = rt->rng;
    if (x == 0) x = UINT64_C(0x9E3779B97F4A7C15);
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    rt->rng = x;
    return x * UINT64_C(0x2545F4914F6CDD1D);
}

static double rng_double(Runtime *rt)
{
    uint64_t v = rng_next(rt);
    return (double)(v >> 11) / (double)(UINT64_C(1) << 53);
}

/* ------------------------------------------------------------------------- */
/* String case mapping and trimming                                          */
/* ------------------------------------------------------------------------- */

static uint32_t fold_case_cp(uint32_t cp, int upper)
{
    /* ASCII first. */
    if (upper) {
        if (cp >= 'a' && cp <= 'z') return cp - 32;
    } else {
        if (cp >= 'A' && cp <= 'Z') return cp + 32;
    }
    /* Latin-1 Supplement. */
    if (upper) {
        if ((cp >= 0x00E0 && cp <= 0x00F6) || (cp >= 0x00F8 && cp <= 0x00FE))
            return cp - 32;
        if (cp == 0x00FF) return 0x0178;
    } else {
        if ((cp >= 0x00C0 && cp <= 0x00D6) || (cp >= 0x00D8 && cp <= 0x00DE))
            return cp + 32;
    }
    /* Yorùbá pairs in Latin Extended Additional. */
    if (upper) {
        if (cp == 0x1EB9) return 0x1EB8;
        if (cp == 0x1ECD) return 0x1ECC;
        if (cp == 0x1E63) return 0x1E62;
    } else {
        if (cp == 0x1EB8) return 0x1EB9;
        if (cp == 0x1ECC) return 0x1ECD;
        if (cp == 0x1E62) return 0x1E63;
    }
    wint_t mapped = upper ? towupper((wint_t)cp) : towlower((wint_t)cp);
    if (mapped != (wint_t)cp) return (uint32_t)mapped;
    return cp;
}

static Value string_map_case(Runtime *rt, Str *s, int upper, int line)
{
    (void)rt;
    (void)line;
    Buf out;
    buf_init(&out);
    size_t i = 0;
    while (i < s->len) {
        size_t start = i;
        uint32_t cp;
        if (!utf8_decode(s->data, s->len, &i, &cp)) {
            buf_append(&out, s->data + start, i - start);
            continue;
        }
        if (upper && cp == 0x00DF) {
            buf_append_cstr(&out, "SS");
            continue;
        }
        buf_append_codepoint(&out, fold_case_cp(cp, upper));
    }
    return string_from_buf(&out);
}

static Value string_trim(Str *s)
{
    size_t first = SIZE_MAX, last = 0, i = 0;
    while (i < s->len) {
        size_t start = i;
        uint32_t cp;
        if (!utf8_decode(s->data, s->len, &i, &cp)) {
            i++;
            cp = 0xFFFD;
        }
        if (!utf8_is_space(cp)) {
            if (first == SIZE_MAX) first = start;
            last = i;
        }
    }
    if (first == SIZE_MAX) return v_str("", 0);
    return v_str(s->data + first, last - first);
}

/* ------------------------------------------------------------------------- */
/* General builtins                                                          */
/* ------------------------------------------------------------------------- */

static Value do_print(Runtime *rt, Value *args, int nargs, int line, int newline)
{
    (void)rt;
    (void)line;
    Buf b;
    buf_init(&b);
    for (int i = 0; i < nargs; i++) {
        if (newline && i) buf_append_char(&b, ' ');
        value_format(&b, args[i], 0);
    }
    if (newline) buf_append_char(&b, '\n');
    if (b.len) fwrite(b.data, 1, b.len, stdout);
    buf_free(&b);
    return v_nil();
}

static Value do_readfile(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_READFILE, nargs, 1, 1, line);
    Str *path = need_string(rt, args[0], line, "path");
    if (memchr(path->data, '\0', path->len)) {
        runtime_error(rt, line, "cannot read '%.*s': path contains NUL",
                      (int)path->len, path->data);
    }
    FILE *f = fopen(path->data, "rb");
    if (!f) {
        runtime_error(rt, line, "cannot read '%s': %s", path->data, strerror(errno));
    }
    Buf b;
    buf_init(&b);
    char chunk[8192];
    for (;;) {
        size_t n = fread(chunk, 1, sizeof(chunk), f);
        if (n) buf_append(&b, chunk, n);
        if (n < sizeof(chunk)) {
            if (ferror(f)) {
                int e = errno;
                fclose(f);
                buf_free(&b);
                runtime_error(rt, line, "cannot read '%s': %s", path->data, strerror(e));
            }
            break;
        }
    }
    fclose(f);
    if (!utf8_valid(b.data ? b.data : "", b.len)) {
        buf_free(&b);
        runtime_error(rt, line, "cannot read '%s': stream did not contain valid UTF-8",
                      path->data);
    }
    return string_from_buf(&b);
}

static Value do_writefile(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_WRITEFILE, nargs, 2, 2, line);
    Str *path = need_string(rt, args[0], line, "path");
    Str *text = need_string(rt, args[1], line, "text");
    if (memchr(path->data, '\0', path->len)) {
        runtime_error(rt, line, "cannot write '%.*s': path contains NUL",
                      (int)path->len, path->data);
    }
    FILE *f = fopen(path->data, "wb");
    if (!f) {
        runtime_error(rt, line, "cannot write '%s': %s", path->data, strerror(errno));
    }
    size_t wrote = text->len ? fwrite(text->data, 1, text->len, f) : 0;
    int bad = wrote != text->len;
    int e = errno;
    if (fclose(f) != 0) {
        bad = 1;
        e = errno;
    }
    if (bad) {
        runtime_error(rt, line, "cannot write '%s': %s", path->data, strerror(e));
    }
    return v_nil();
}

static Value do_range(Runtime *rt, Value *args, int nargs, int line)
{
    if (nargs < 1 || nargs > 3) {
        runtime_error(rt, line, "range expects 1 to 3 arguments");
    }
    double start, end, step = 1.0;
    double a;
    if (!value_as_double(args[0], &a)) {
        runtime_error(rt, line, "range bounds must be numbers");
    }
    if (nargs == 1) {
        start = 0.0;
        end = a;
    } else {
        double b;
        if (!value_as_double(args[1], &b)) {
            runtime_error(rt, line, "range bounds must be numbers");
        }
        start = a;
        end = b;
    }
    if (nargs == 3) {
        if (!value_as_double(args[2], &step)) {
            runtime_error(rt, line, "range step must be a number");
        }
    }
    if (step == 0.0) runtime_error(rt, line, "range step must not be zero");
    List *out = list_new();
    double cur = start;
    long count = 0;
    while ((step > 0.0 && cur < end) || (step < 0.0 && cur > end)) {
        list_push(out, v_num(cur));
        cur += step;
        count++;
        if (count > 1000000L) runtime_error(rt, line, "range is too large");
    }
    return v_list(out);
}

static int compare_for_minmax(Value a, Value b)
{
    if (a.kind == V_STR && b.kind == V_STR) {
        size_t n = a.as.string->len < b.as.string->len ? a.as.string->len : b.as.string->len;
        int c = n ? memcmp(a.as.string->data, b.as.string->data, n) : 0;
        if (c == 0) c = (a.as.string->len > b.as.string->len) -
                        (a.as.string->len < b.as.string->len);
        return c < 0 ? -1 : c > 0 ? 1 : 0;
    }
    if (a.kind == V_BOOL && b.kind == V_BOOL) {
        return (a.as.boolean > b.as.boolean) - (a.as.boolean < b.as.boolean);
    }
    double x, y;
    if (value_as_double(a, &x) && value_as_double(b, &y)) {
        if (isnan(x) || isnan(y)) return 2;
        return (x > y) - (x < y);
    }
    return 2;
}

static Value do_minmax(Runtime *rt, Value *args, int nargs, int line, int is_max)
{
    if (nargs == 0) {
        runtime_error(rt, line, "%s needs at least one argument", is_max ? "max" : "min");
    }
    Value *items = args;
    int count = nargs;
    int copied = 0;
    if (nargs == 1 && args[0].kind == V_LIST) {
        items = args[0].as.list->items;
        count = (int)args[0].as.list->len;
        copied = 1;
    }
    if (count == 0) {
        runtime_error(rt, line, "%s of an empty list", is_max ? "max" : "min");
    }
    Value best = items[0];
    for (int i = 1; i < count; i++) {
        int c = compare_for_minmax(items[i], best);
        if (c == 2) {
            runtime_error(rt, line, "%s: values are not comparable",
                          is_max ? "max" : "min");
        }
        if ((!is_max && c < 0) || (is_max && c > 0)) best = items[i];
    }
    (void)copied;
    return best;
}

static Value do_substring(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_SUBSTRING, nargs, 2, 3, line);
    Str *s = need_string(rt, args[0], line, "string");
    int64_t start_i = need_int(rt, args[1], line, "substring start");
    int64_t len = (int64_t)utf8_count(s->data, s->len);
    int64_t start = start_i < 0 ? len + start_i : start_i;
    if (start < 0) start = 0;
    if (start > len) start = len;
    int64_t end = len;
    if (nargs == 3) {
        int64_t n = need_int(rt, args[2], line, "substring length");
        if (n <= 0) end = start;
        else if (n > len - start) end = len;
        else end = start + n;
    }
    if (end < start) end = start;
    size_t a = utf8_byte_offset(s->data, s->len, (size_t)start);
    size_t b = utf8_byte_offset(s->data, s->len, (size_t)end);
    return v_str(s->data + a, b - a);
}

static Value do_index_of(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_INDEX_OF, nargs, 2, 2, line);
    if (args[0].kind == V_STR) {
        Str *s = args[0].as.string;
        Str *needle = need_string(rt, args[1], line, "needle");
        if (needle->len == 0) return v_num(0);
        size_t at = 0;
        if (!search_mem(s->data, s->len, needle->data, needle->len, 0, &at))
            return v_num(-1);
        return v_num((double)utf8_count_prefix(s->data, at));
    }
    if (args[0].kind == V_LIST) {
        List *l = args[0].as.list;
        for (size_t i = 0; i < l->len; i++) {
            if (value_equal(l->items[i], args[1])) return v_num((double)i);
        }
        return v_num(-1);
    }
    runtime_error(rt, line, "index_of expects a string or list, got %s",
                  value_type_name(args[0]));
}

static Value do_split(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_SPLIT, nargs, 2, 2, line);
    Str *s = need_string(rt, args[0], line, "string");
    Str *sep = need_string(rt, args[1], line, "separator");
    List *out = list_new();
    if (sep->len == 0) {
        size_t i = 0;
        while (i < s->len) {
            size_t start = i;
            uint32_t cp;
            if (!utf8_decode(s->data, s->len, &i, &cp)) i++;
            list_push(out, v_str(s->data + start, i - start));
        }
        return v_list(out);
    }
    size_t pos = 0;
    for (;;) {
        size_t at = 0;
        const char *found = search_mem(s->data, s->len, sep->data, sep->len, pos, &at);
        if (!found) {
            list_push(out, v_str(s->data + pos, s->len - pos));
            break;
        }
        list_push(out, v_str(s->data + pos, at - pos));
        pos = at + sep->len;
    }
    return v_list(out);
}

static Value do_reverse(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_REVERSE, nargs, 1, 1, line);
    if (args[0].kind == V_LIST) {
        List *src = args[0].as.list;
        List *out = list_new();
        list_reserve(out, src->len);
        for (size_t i = src->len; i > 0; i--) list_push(out, src->items[i - 1]);
        return v_list(out);
    }
    if (args[0].kind == V_STR) {
        Str *s = args[0].as.string;
        size_t n = utf8_count(s->data, s->len);
        size_t *starts = xmalloc((n ? n : 1) * sizeof(size_t));
        size_t *lens = xmalloc((n ? n : 1) * sizeof(size_t));
        size_t i = 0, k = 0;
        while (i < s->len) {
            size_t start = i;
            uint32_t cp;
            if (!utf8_decode(s->data, s->len, &i, &cp)) i++;
            starts[k] = start;
            lens[k] = i - start;
            k++;
        }
        Buf b;
        buf_init(&b);
        for (size_t j = k; j > 0; j--) buf_append(&b, s->data + starts[j - 1], lens[j - 1]);
        free(starts);
        free(lens);
        return string_from_buf(&b);
    }
    runtime_error(rt, line, "reverse expects a string or list, got %s",
                  value_type_name(args[0]));
}

static Value do_case(Runtime *rt, Value *args, int nargs, int line, int which)
{
    need_arity(rt, which == 2 ? BI_TRIM : (which ? BI_UPPER : BI_LOWER),
               nargs, 1, 1, line);
    Str *s = need_string(rt, args[0], line, "string");
    if (which == 2) return string_trim(s);
    return string_map_case(rt, s, which, line);
}

static Value do_sumavgprod(Runtime *rt, BuiltinId id, Value *args, int nargs, int line)
{
    need_arity(rt, id, nargs, 1, 1, line);
    Value *items = args;
    int count = nargs;
    if (args[0].kind == V_LIST) {
        items = args[0].as.list->items;
        count = (int)args[0].as.list->len;
    }
    if (id == BI_AVG && count == 0) runtime_error(rt, line, "avg of an empty list");
    Value acc = v_num(id == BI_PROD ? 1.0 : 0.0);
    for (int i = 0; i < count; i++) {
        acc = value_binary_op(rt, id == BI_PROD ? BIN_MUL : BIN_ADD, acc, items[i], line);
    }
    if (id == BI_AVG) {
        acc = value_binary_op(rt, BIN_DIV, acc, v_num((double)count), line);
    }
    return acc;
}

/* ------------------------------------------------------------------------- */
/* Distribution builtins                                                     */
/* ------------------------------------------------------------------------- */

static Value do_flip(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_FLIP, nargs, 1, 1, line);
    double p;
    if (!value_as_double(args[0], &p)) {
        runtime_error(rt, line, "flip expects a probability");
    }
    if (!(p >= 0.0 && p <= 1.0)) {
        runtime_error(rt, line, "flip probability must be between 0 and 1");
    }
    Dist *d = dist_new(2);
    dist_set(d, 0, 1.0 - p, v_bool(0));
    dist_set(d, 1, p, v_bool(1));
    return v_dist(d);
}

static Value do_die(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_DIE, nargs, 1, 1, line);
    int64_t n;
    if (!value_as_int(args[0], &n)) runtime_error(rt, line, "die expects an integer");
    if (n <= 0 || n > 1000000) {
        runtime_error(rt, line, "die sides must be between 1 and 1000000");
    }
    Dist *d = dist_new((size_t)n);
    double w = 1.0 / (double)n;
    for (int64_t i = 1; i <= n; i++) dist_set(d, (size_t)(i - 1), w, v_num((double)i));
    return v_dist(d);
}

static Value do_choose(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_CHOOSE, nargs, 1, 1, line);
    Value *items = args;
    int count = 1;
    if (args[0].kind == V_LIST) {
        items = args[0].as.list->items;
        count = (int)args[0].as.list->len;
    }
    if (count == 0) runtime_error(rt, line, "choose of an empty list");
    Dist *d = dist_new((size_t)count);
    double w = 1.0 / (double)count;
    for (int i = 0; i < count; i++) dist_set(d, (size_t)i, w, items[i]);
    return v_dist(d);
}

static Value do_weighted(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_WEIGHTED, nargs, 2, 2, line);
    if (args[0].kind != V_LIST || args[1].kind != V_LIST) {
        runtime_error(rt, line, "weighted expects two lists");
    }
    List *vals = args[0].as.list, *ws = args[1].as.list;
    if (vals->len != ws->len || vals->len == 0) {
        runtime_error(rt, line, "weighted expects equal-length, non-empty lists");
    }
    double total = 0.0;
    double *weights = xmalloc(vals->len * sizeof(double));
    for (size_t i = 0; i < vals->len; i++) {
        double x;
        if (!value_as_double(ws->items[i], &x)) {
            free(weights);
            runtime_error(rt, line, "weights must be numeric");
        }
        if (x < 0.0 || !isfinite(x)) {
            free(weights);
            runtime_error(rt, line, "weights must be finite and non-negative");
        }
        weights[i] = x;
        total += x;
    }
    if (total <= 0.0) {
        free(weights);
        runtime_error(rt, line, "total weight must be positive");
    }
    Dist *d = dist_new(vals->len);
    for (size_t i = 0; i < vals->len; i++) {
        dist_set(d, i, weights[i] / total, vals->items[i]);
    }
    free(weights);
    return v_dist(d);
}

static Value do_sample(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_SAMPLE, nargs, 1, 1, line);
    if (args[0].kind != V_DIST) return args[0];
    Dist *d = args[0].as.dist;
    if (d->len == 0) runtime_error(rt, line, "cannot sample an empty distribution");
    double total = 0.0;
    for (size_t i = 0; i < d->len; i++) total += d->weights[i];
    if (total <= 0.0) runtime_error(rt, line, "distribution has zero total weight");
    double r = rng_double(rt) * total;
    double acc = 0.0;
    size_t chosen = d->len - 1;
    for (size_t i = 0; i < d->len; i++) {
        acc += d->weights[i];
        if (r <= acc) {
            chosen = i;
            break;
        }
    }
    return d->values[chosen];
}

static Value do_expect(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_EXPECT, nargs, 1, 1, line);
    if (args[0].kind != V_DIST) {
        double n;
        if (value_as_double(args[0], &n)) return v_num(n);
        runtime_error(rt, line, "expect needs a numeric distribution");
    }
    Dist *d = args[0].as.dist;
    double total = 0.0, e = 0.0;
    for (size_t i = 0; i < d->len; i++) {
        double n;
        if (!value_as_double(d->values[i], &n)) {
            runtime_error(rt, line, "expect needs numeric outcomes");
        }
        total += d->weights[i];
        e += d->weights[i] * n;
    }
    if (total <= 0.0) runtime_error(rt, line, "distribution has zero total weight");
    return v_num(e / total);
}

static Value do_seed(Runtime *rt, Value *args, int nargs, int line)
{
    need_arity(rt, BI_SEED, nargs, 1, 1, line);
    int64_t n;
    if (!value_as_int(args[0], &n)) runtime_error(rt, line, "seed expects an integer");
    rt->rng = (uint64_t)n;
    return v_nil();
}

/* ------------------------------------------------------------------------- */
/* Dispatch                                                                  */
/* ------------------------------------------------------------------------- */

Value call_builtin(Runtime *rt, BuiltinId id, Value *args, int nargs, int line, Env *env)
{
    switch (id) {
    case BI_PRINT:
        return do_print(rt, args, nargs, line, 1);
    case BI_WRITE:
        return do_print(rt, args, nargs, line, 0);
    case BI_READFILE:
        return do_readfile(rt, args, nargs, line);
    case BI_WRITEFILE:
        return do_writefile(rt, args, nargs, line);
    case BI_LENGTH: {
        need_arity(rt, id, nargs, 1, 1, line);
        size_t n;
        if (args[0].kind == V_LIST) n = args[0].as.list->len;
        else if (args[0].kind == V_STR) n = utf8_count(args[0].as.string->data, args[0].as.string->len);
        else {
            runtime_error(rt, line, "length expects a list or string, got %s",
                          value_type_name(args[0]));
            n = 0;
        }
        return v_num((double)n);
    }
    case BI_TYPE_OF:
        need_arity(rt, id, nargs, 1, 1, line);
        return v_cstr(value_type_name(args[0]));
    case BI_STR: {
        need_arity(rt, id, nargs, 1, 1, line);
        size_t n;
        char *s = value_to_string(args[0], &n);
        Value r = v_str(s, n);
        free(s);
        return r;
    }
    case BI_NUM: {
        need_arity(rt, id, nargs, 1, 1, line);
        if (args[0].kind == V_NUM || args[0].kind == V_INT) return args[0];
        if (args[0].kind == V_BOOL) return v_num(args[0].as.boolean ? 1.0 : 0.0);
        if (args[0].kind == V_STR) {
            double n;
            if (!value_number_parse(args[0].as.string->data, args[0].as.string->len, &n)) {
                runtime_error(rt, line, "invalid number '%.*s'",
                              (int)args[0].as.string->len, args[0].as.string->data);
            }
            return v_num(n);
        }
        runtime_error(rt, line, "cannot convert %s to a number", value_type_name(args[0]));
    }
    case BI_ABS:
        need_arity(rt, id, nargs, 1, 1, line);
        if (args[0].kind == V_NUM) return v_num(fabs(args[0].as.number));
        if (args[0].kind == V_INT) return v_int(wrapping_abs64(args[0].as.integer));
        runtime_error(rt, line, "abs expects a number, got %s", value_type_name(args[0]));
    case BI_MIN:
    case BI_MAX:
        return do_minmax(rt, args, nargs, line, id == BI_MAX);
    case BI_SIN:
    case BI_COS:
    case BI_EXP:
    case BI_LOG: {
        need_arity(rt, id, nargs, 1, 1, line);
        double n;
        if (!value_as_double(args[0], &n)) {
            runtime_error(rt, line, "%s expects a number or expression", builtin_name(id));
        }
        if (id == BI_SIN) return v_num(sin(n));
        if (id == BI_COS) return v_num(cos(n));
        if (id == BI_EXP) return v_num(exp(n));
        return v_num(log(n));
    }
    case BI_SQRT: {
        need_arity(rt, id, nargs, 1, 1, line);
        double n;
        if (!value_as_double(args[0], &n)) {
            runtime_error(rt, line, "sqrt expects a number, got %s", value_type_name(args[0]));
        }
        if (n < 0.0) runtime_error(rt, line, "sqrt of a negative number");
        return v_num(sqrt(n));
    }
    case BI_FLOOR:
    case BI_CEIL: {
        need_arity(rt, id, nargs, 1, 1, line);
        if (args[0].kind == V_INT) return args[0];
        if (args[0].kind == V_NUM) {
            return v_num(id == BI_FLOOR ? floor(args[0].as.number) : ceil(args[0].as.number));
        }
        runtime_error(rt, line, "%s expects a number", builtin_name(id));
    }
    case BI_RANGE:
        return do_range(rt, args, nargs, line);
    case BI_MAP:
    case BI_FILTER: {
        need_arity(rt, id, nargs, 2, 2, line);
        int count = 0;
        Value *items = iterable_items(rt, args[0], line, &count);
        Value f = args[1];
        List *out = list_new();
        for (int i = 0; i < count; i++) {
            Value one = items[i];
            Value r = call_value(rt, f, &one, 1, line, env);
            if (id == BI_MAP) list_push(out, r);
            else if (value_truthy(r)) list_push(out, one);
        }
        free(items);
        return v_list(out);
    }
    case BI_REDUCE: {
        need_arity(rt, id, nargs, 2, 3, line);
        int count = 0;
        Value *items = iterable_items(rt, args[0], line, &count);
        Value acc;
        Value f;
        int skip;
        if (nargs == 3) {
            acc = args[1];
            f = args[2];
            skip = 0;
        } else {
            if (count == 0) {
                free(items);
                runtime_error(rt, line, "reduce of an empty list without an initial value");
            }
            acc = items[0];
            f = args[1];
            skip = 1;
        }
        for (int i = skip; i < count; i++) {
            Value pair[2] = {acc, items[i]};
            acc = call_value(rt, f, pair, 2, line, env);
        }
        free(items);
        return acc;
    }
    case BI_PUSH:
        need_arity(rt, id, nargs, 2, 2, line);
        if (args[0].kind != V_LIST) {
            runtime_error(rt, line, "push expects a list, got %s", value_type_name(args[0]));
        }
        list_push(args[0].as.list, args[1]);
        return v_nil();
    case BI_POP:
        need_arity(rt, id, nargs, 1, 1, line);
        if (args[0].kind != V_LIST) {
            runtime_error(rt, line, "pop expects a list, got %s", value_type_name(args[0]));
        }
        if (args[0].as.list->len == 0) runtime_error(rt, line, "pop from an empty list");
        return args[0].as.list->items[--args[0].as.list->len];
    case BI_JOIN: {
        need_arity(rt, id, nargs, 1, 2, line);
        Value *items = args;
        int count = 1;
        if (args[0].kind == V_LIST) {
            items = args[0].as.list->items;
            count = (int)args[0].as.list->len;
        }
        Str *sep = NULL;
        if (nargs == 2) sep = need_string(rt, args[1], line, "separator");
        Buf b;
        buf_init(&b);
        for (int i = 0; i < count; i++) {
            if (i && sep) buf_append(&b, sep->data, sep->len);
            value_format(&b, items[i], 0);
        }
        return string_from_buf(&b);
    }
    case BI_SPLIT:
        return do_split(rt, args, nargs, line);
    case BI_UPPER:
        return do_case(rt, args, nargs, line, 1);
    case BI_LOWER:
        return do_case(rt, args, nargs, line, 0);
    case BI_TRIM:
        return do_case(rt, args, nargs, line, 2);
    case BI_SUBSTRING:
        return do_substring(rt, args, nargs, line);
    case BI_CONTAINS: {
        need_arity(rt, id, nargs, 2, 2, line);
        if (args[0].kind == V_STR) {
            Str *s = args[0].as.string;
            Str *needle = need_string(rt, args[1], line, "needle");
            size_t at;
            return v_bool(search_mem(s->data, s->len, needle->data, needle->len, 0, &at) != NULL);
        }
        if (args[0].kind == V_LIST) {
            List *l = args[0].as.list;
            for (size_t i = 0; i < l->len; i++) {
                if (value_equal(l->items[i], args[1])) return v_bool(1);
            }
            return v_bool(0);
        }
        runtime_error(rt, line, "contains expects a string or list, got %s",
                      value_type_name(args[0]));
    }
    case BI_INDEX_OF:
        return do_index_of(rt, args, nargs, line);
    case BI_REVERSE:
        return do_reverse(rt, args, nargs, line);
    case BI_SUM:
    case BI_AVG:
    case BI_PROD:
        return do_sumavgprod(rt, id, args, nargs, line);
    case BI_CONCAT:
        need_arity(rt, id, nargs, 2, 2, line);
        if (args[0].kind == V_LIST && args[1].kind == V_LIST) {
            List *out = list_new();
            List *a = args[0].as.list, *b = args[1].as.list;
            list_reserve(out, a->len + b->len);
            for (size_t i = 0; i < a->len; i++) list_push(out, a->items[i]);
            for (size_t i = 0; i < b->len; i++) list_push(out, b->items[i]);
            return v_list(out);
        }
        if (args[0].kind == V_STR && args[1].kind == V_STR) {
            Buf b;
            buf_init(&b);
            buf_append(&b, args[0].as.string->data, args[0].as.string->len);
            buf_append(&b, args[1].as.string->data, args[1].as.string->len);
            return string_from_buf(&b);
        }
        runtime_error(rt, line, "concat expects two lists or two strings");
    case BI_FLIP:
        return do_flip(rt, args, nargs, line);
    case BI_DIE:
        return do_die(rt, args, nargs, line);
    case BI_CHOOSE:
        return do_choose(rt, args, nargs, line);
    case BI_WEIGHTED:
        return do_weighted(rt, args, nargs, line);
    case BI_SAMPLE:
        return do_sample(rt, args, nargs, line);
    case BI_EXPECT:
        return do_expect(rt, args, nargs, line);
    case BI_SEED:
        return do_seed(rt, args, nargs, line);
    case BI_COUNT:
        break;
    }
    runtime_error(rt, line, "unknown builtin");
}
