#include "ayo.h"

/* ------------------------------------------------------------------------- */
/* Allocation and byte buffers                                               */
/* ------------------------------------------------------------------------- */

void *xmalloc(size_t n)
{
    if (n == 0) n = 1;
    void *p = malloc(n);
    if (!p) {
        fputs("ayo: out of memory\n", stderr);
        exit(1);
    }
    return p;
}

void *xrealloc(void *p, size_t n)
{
    if (n == 0) n = 1;
    void *q = realloc(p, n);
    if (!q) {
        fputs("ayo: out of memory\n", stderr);
        exit(1);
    }
    return q;
}

char *xstrndup(const char *s, size_t n)
{
    char *p = xmalloc(n + 1);
    if (n) memcpy(p, s, n);
    p[n] = '\0';
    return p;
}

char *xstrdup(const char *s)
{
    return xstrndup(s, strlen(s));
}

void buf_init(Buf *b)
{
    b->data = NULL;
    b->len = 0;
    b->cap = 0;
}

void buf_clear(Buf *b)
{
    b->len = 0;
    if (b->data) b->data[0] = '\0';
}

void buf_free(Buf *b)
{
    free(b->data);
    b->data = NULL;
    b->len = 0;
    b->cap = 0;
}

void buf_reserve(Buf *b, size_t extra)
{
    if (extra > SIZE_MAX - b->len - 1) {
        fputs("ayo: string is too large\n", stderr);
        exit(1);
    }
    size_t need = b->len + extra + 1;
    if (need <= b->cap) return;
    size_t cap = b->cap ? b->cap : 32;
    while (cap < need) {
        if (cap > SIZE_MAX / 2) {
            cap = need;
            break;
        }
        cap *= 2;
    }
    b->data = xrealloc(b->data, cap);
    b->cap = cap;
}

void buf_append(Buf *b, const void *data, size_t n)
{
    buf_reserve(b, n);
    if (n) memcpy(b->data + b->len, data, n);
    b->len += n;
    b->data[b->len] = '\0';
}

void buf_append_cstr(Buf *b, const char *s)
{
    buf_append(b, s, strlen(s));
}

void buf_append_char(Buf *b, char c)
{
    buf_append(b, &c, 1);
}

void buf_appendf(Buf *b, const char *fmt, ...)
{
    va_list ap;
    va_start(ap, fmt);
    va_list copy;
    va_copy(copy, ap);
    int n = vsnprintf(NULL, 0, fmt, copy);
    va_end(copy);
    if (n < 0) {
        va_end(ap);
        return;
    }
    buf_reserve(b, (size_t)n);
    vsnprintf(b->data + b->len, (size_t)n + 1, fmt, ap);
    b->len += (size_t)n;
    va_end(ap);
}

char *buf_take(Buf *b, size_t *len)
{
    if (len) *len = b->len;
    if (!b->data) {
        char *p = xstrdup("");
        return p;
    }
    char *p = b->data;
    b->data = NULL;
    b->len = 0;
    b->cap = 0;
    return p;
}

void buf_append_codepoint(Buf *b, uint32_t cp)
{
    char tmp[4];
    size_t n;
    if (cp <= 0x7F) {
        tmp[0] = (char)cp;
        n = 1;
    } else if (cp <= 0x7FF) {
        tmp[0] = (char)(0xC0 | (cp >> 6));
        tmp[1] = (char)(0x80 | (cp & 0x3F));
        n = 2;
    } else if (cp <= 0xFFFF) {
        tmp[0] = (char)(0xE0 | (cp >> 12));
        tmp[1] = (char)(0x80 | ((cp >> 6) & 0x3F));
        tmp[2] = (char)(0x80 | (cp & 0x3F));
        n = 3;
    } else if (cp <= 0x10FFFF) {
        tmp[0] = (char)(0xF0 | (cp >> 18));
        tmp[1] = (char)(0x80 | ((cp >> 12) & 0x3F));
        tmp[2] = (char)(0x80 | ((cp >> 6) & 0x3F));
        tmp[3] = (char)(0x80 | (cp & 0x3F));
        n = 4;
    } else {
        cp = 0xFFFD;
        tmp[0] = (char)0xEF;
        tmp[1] = (char)0xBF;
        tmp[2] = (char)0xBD;
        n = 3;
    }
    buf_append(b, tmp, n);
}

/* ------------------------------------------------------------------------- */
/* UTF-8 helpers                                                             */
/* ------------------------------------------------------------------------- */

/* Strict decoder. On success stores the codepoint and advances *pos. */
int utf8_decode(const char *s, size_t len, size_t *pos, uint32_t *cp)
{
    size_t i = *pos;
    if (i >= len) return 0;
    const unsigned char *p = (const unsigned char *)s;
    unsigned char c = p[i];
    if (c < 0x80) {
        *cp = c;
        *pos = i + 1;
        return 1;
    }
    int need;
    uint32_t v;
    if ((c & 0xE0) == 0xC0) {
        need = 1;
        v = c & 0x1F;
        if (v < 2) return 0;
    } else if ((c & 0xF0) == 0xE0) {
        need = 2;
        v = c & 0x0F;
    } else if ((c & 0xF8) == 0xF0) {
        need = 3;
        v = c & 0x07;
        if (v > 4) return 0;
    } else {
        return 0;
    }
    if (i + (size_t)need >= len) return 0;
    for (int k = 1; k <= need; k++) {
        unsigned char d = p[i + (size_t)k];
        if ((d & 0xC0) != 0x80) return 0;
        v = (v << 6) | (d & 0x3F);
    }
    if (need == 2 && v < 0x800) return 0;
    if (need == 3 && v < 0x10000) return 0;
    if (v > 0x10FFFF || (v >= 0xD800 && v <= 0xDFFF)) return 0;
    *cp = v;
    *pos = i + (size_t)need + 1;
    return 1;
}

int utf8_valid(const char *s, size_t len)
{
    size_t i = 0;
    while (i < len) {
        uint32_t cp;
        if (!utf8_decode(s, len, &i, &cp)) return 0;
    }
    return 1;
}

size_t utf8_count(const char *s, size_t len)
{
    size_t i = 0, n = 0;
    while (i < len) {
        uint32_t cp;
        if (!utf8_decode(s, len, &i, &cp)) {
            i++;
        } else {
            n++;
        }
    }
    return n;
}

size_t utf8_count_prefix(const char *s, size_t nbytes)
{
    return utf8_count(s, nbytes);
}

size_t utf8_byte_offset(const char *s, size_t len, size_t char_index)
{
    size_t i = 0, n = 0;
    while (i < len && n < char_index) {
        uint32_t cp;
        if (!utf8_decode(s, len, &i, &cp)) {
            i++;
        } else {
            n++;
        }
    }
    return i;
}

int utf8_is_space(uint32_t cp)
{
    if (cp == 0x20 || (cp >= 0x09 && cp <= 0x0D)) return 1;
    if (cp == 0x85 || cp == 0xA0 || cp == 0x1680) return 1;
    if (cp >= 0x2000 && cp <= 0x200A) return 1;
    if (cp == 0x2028 || cp == 0x2029 || cp == 0x202F || cp == 0x205F || cp == 0x3000) return 1;
    return 0;
}

int utf8_is_ident_start(uint32_t cp)
{
    if (cp < 0x80) {
        return (cp >= 'a' && cp <= 'z') || (cp >= 'A' && cp <= 'Z') || cp == '_';
    }
    /* Fast, locale-independent coverage for Latin-derived scripts (Yorùbá). */
    if (cp >= 0x00C0 && cp <= 0x02AF) {
        if (cp == 0x00D7 || cp == 0x00F7) return 0;
        return 1;
    }
    if (cp >= 0x1E00 && cp <= 0x1EFF) return 1;
    if (cp >= 0x0370 && cp <= 0x052F) return 1;
    if (cp >= 0x1780 && cp <= 0x17FF) return 1;
    return iswalpha((wint_t)cp) != 0;
}

int utf8_is_ident_continue(uint32_t cp)
{
    if (cp < 0x80) {
        return (cp >= 'a' && cp <= 'z') || (cp >= 'A' && cp <= 'Z') ||
               (cp >= '0' && cp <= '9') || cp == '_';
    }
    if (cp >= 0x0300 && cp <= 0x036F) return 1;
    if (cp == 0x200C || cp == 0x200D) return 1;
    if (cp >= 0x00C0 && cp <= 0x02AF) {
        if (cp == 0x00D7 || cp == 0x00F7) return 0;
        return 1;
    }
    if (cp >= 0x1E00 && cp <= 0x1EFF) return 1;
    if (cp >= 0x0370 && cp <= 0x052F) return 1;
    if (cp >= 0x1780 && cp <= 0x17FF) return 1;
    return iswalnum((wint_t)cp) != 0;
}

/* ------------------------------------------------------------------------- */
/* Lexer                                                                     */
/* ------------------------------------------------------------------------- */

typedef struct TokenVec {
    Token *items;
    int count;
    int cap;
} TokenVec;

static void tv_push(TokenVec *v, Token t)
{
    if (v->count == v->cap) {
        v->cap = v->cap ? v->cap * 2 : 64;
        v->items = xrealloc(v->items, (size_t)v->cap * sizeof(Token));
    }
    v->items[v->count++] = t;
}

/* The lexer uses a tiny setjmp wrapper so its error path can be noreturn. */
typedef struct {
    ParseError *err;
    jmp_buf jmp;
} LexCtx;

static void lex_raise(LexCtx *lc, int line, int incomplete, const char *fmt, ...)
    __attribute__((noreturn, format(printf, 4, 5)));

static void lex_raise(LexCtx *lc, int line, int incomplete, const char *fmt, ...)
{
    lc->err->line = line;
    lc->err->incomplete = incomplete;
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(lc->err->message, sizeof(lc->err->message), fmt, ap);
    va_end(ap);
    longjmp(lc->jmp, 1);
}

static Token make_token(TokType type, int line)
{
    Token t;
    memset(&t, 0, sizeof(t));
    t.type = type;
    t.line = line;
    return t;
}

static void push_tok(TokenVec *out, TokType type, int line)
{
    tv_push(out, make_token(type, line));
}

static void lex_number(const char *s, size_t len, size_t *ip, int line, TokenVec *out, LexCtx *lc)
{
    size_t i = *ip, start = i;
    if (s[i] == '0' && i + 1 < len &&
        (s[i + 1] == 'x' || s[i + 1] == 'X' || s[i + 1] == 'b' || s[i + 1] == 'B' ||
         s[i + 1] == 'o' || s[i + 1] == 'O')) {
        i += 2;
        while (i < len && (isalnum((unsigned char)s[i]) || s[i] == '_')) i++;
    } else {
        while (i < len && ((s[i] >= '0' && s[i] <= '9') || s[i] == '_')) i++;
        if (i + 1 < len && s[i] == '.' && s[i + 1] >= '0' && s[i + 1] <= '9') {
            i++;
            while (i < len && s[i] >= '0' && s[i] <= '9') i++;
        }
        if (i < len && (s[i] == 'e' || s[i] == 'E')) {
            size_t save = i;
            i++;
            if (i < len && (s[i] == '+' || s[i] == '-')) i++;
            if (i < len && s[i] >= '0' && s[i] <= '9') {
                while (i < len && s[i] >= '0' && s[i] <= '9') i++;
            } else {
                i = save;
            }
        }
    }
    Buf clean;
    buf_init(&clean);
    for (size_t k = start; k < i; k++) {
        if (s[k] != '_') buf_append_char(&clean, s[k]);
    }
    Token t = make_token(TOK_NUMBER, line);
    size_t n = 0;
    t.text = buf_take(&clean, &n);
    t.len = n;
    if (!parse_number_text(t.text, t.len, &t.number)) {
        lex_raise(lc, line, 0, "invalid number '%s'", t.text);
    }
    *ip = i;
    tv_push(out, t);
}

int lex_source(const char *source, Token **tokens, int *count, ParseError *err)
{
    memset(err, 0, sizeof(*err));
    LexCtx lc;
    lc.err = err;
    TokenVec out = {0};
    if (setjmp(lc.jmp) != 0) {
        *tokens = out.items;
        *count = out.count;
        return -1;
    }

    size_t len = strlen(source), i = 0;
    int line = 1;
    while (i < len) {
        unsigned char c = (unsigned char)source[i];

        if (c == ' ' || c == '\t' || c == '\r') {
            i++;
            continue;
        }
        if (c == 0xEF && i + 2 < len && (unsigned char)source[i + 1] == 0xBB &&
            (unsigned char)source[i + 2] == 0xBF) {
            i += 3;
            continue;
        }
        if (c == '\n') {
            push_tok(&out, TOK_NEWLINE, line);
            line++;
            i++;
            continue;
        }
        if (c == '#') {
            while (i < len && source[i] != '\n') i++;
            continue;
        }
        if (c == '"') {
            int start_line = line;
            i++;
            Buf b;
            buf_init(&b);
            int closed = 0;
            while (i < len) {
                unsigned char ch = (unsigned char)source[i];
                if (ch == '"') {
                    i++;
                    closed = 1;
                    break;
                }
                if (ch == '\n') {
                    lex_raise(&lc, start_line, 0, "unterminated string literal");
                }
                if (ch == '\\') {
                    i++;
                    if (i >= len) {
                        lex_raise(&lc, start_line, 1, "unterminated escape sequence");
                    }
                    char esc = source[i];
                    switch (esc) {
                    case 'n': buf_append_char(&b, '\n'); i++; break;
                    case 't': buf_append_char(&b, '\t'); i++; break;
                    case 'r': buf_append_char(&b, '\r'); i++; break;
                    case '0': buf_append_char(&b, '\0'); i++; break;
                    case '"': buf_append_char(&b, '"'); i++; break;
                    case '\\': buf_append_char(&b, '\\'); i++; break;
                    case 'u': {
                        i++;
                        if (i >= len || source[i] != '{') {
                            lex_raise(&lc, start_line, 0,
                                      "use \\u{XXXX} for Unicode escapes");
                        }
                        i++;
                        size_t hs = i;
                        while (i < len && source[i] != '}') i++;
                        if (i >= len) {
                            lex_raise(&lc, start_line, 1, "unterminated Unicode escape");
                        }
                        if (i == hs || i - hs > 8) {
                            lex_raise(&lc, start_line, 0, "invalid Unicode escape");
                        }
                        uint32_t cp = 0;
                        for (size_t k = hs; k < i; k++) {
                            char h = source[k];
                            int d;
                            if (h >= '0' && h <= '9') d = h - '0';
                            else if (h >= 'a' && h <= 'f') d = h - 'a' + 10;
                            else if (h >= 'A' && h <= 'F') d = h - 'A' + 10;
                            else {
                                lex_raise(&lc, start_line, 0, "invalid Unicode escape");
                                d = 0;
                            }
                            cp = (cp << 4) | (uint32_t)d;
                        }
                        i++; /* } */
                        if (cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) {
                            lex_raise(&lc, start_line, 0, "invalid Unicode code point");
                        }
                        buf_append_codepoint(&b, cp);
                        break;
                    }
                    default:
                        lex_raise(&lc, start_line, 0, "unknown escape '\\%c'", esc);
                    }
                    continue;
                }
                /* Copy a whole UTF-8 sequence (or a raw byte). */
                size_t cp_pos = i;
                uint32_t cp;
                if (ch >= 0x80) {
                    if (!utf8_decode(source, len, &cp_pos, &cp)) {
                        lex_raise(&lc, line, 0, "invalid UTF-8 in source");
                    }
                    buf_append(&b, source + i, cp_pos - i);
                    i = cp_pos;
                } else {
                    buf_append_char(&b, (char)ch);
                    i++;
                }
            }
            if (!closed) {
                lex_raise(&lc, start_line, 1, "unterminated string literal");
            }
            Token t = make_token(TOK_STRING, start_line);
            t.text = buf_take(&b, &t.len);
            tv_push(&out, t);
            continue;
        }
        if ((c >= '0' && c <= '9') ||
            (c == '.' && i + 1 < len && (unsigned char)source[i + 1] >= '0' &&
             (unsigned char)source[i + 1] <= '9')) {
            lex_number(source, len, &i, line, &out, &lc);
            continue;
        }

        /* Identifier, including Yorùbá letters and combining marks. */
        uint32_t cp = 0;
        size_t cp_pos = i;
        if (c >= 0x80) {
            if (!utf8_decode(source, len, &cp_pos, &cp)) {
                lex_raise(&lc, line, 0, "invalid UTF-8 in source");
            }
        } else {
            cp = c;
            cp_pos = i + 1;
        }
        if (utf8_is_ident_start(cp)) {
            size_t start = i;
            i = cp_pos;
            while (i < len) {
                cp_pos = i;
                if ((unsigned char)source[i] >= 0x80) {
                    if (!utf8_decode(source, len, &cp_pos, &cp)) {
                        lex_raise(&lc, line, 0, "invalid UTF-8 in source");
                    }
                } else {
                    cp = (unsigned char)source[i];
                    cp_pos = i + 1;
                }
                if (!utf8_is_ident_continue(cp)) break;
                i = cp_pos;
            }
            Token t = make_token(TOK_IDENT, line);
            t.text = xstrndup(source + start, i - start);
            t.len = i - start;
            tv_push(&out, t);
            continue;
        }

        /* Two-character ASCII operators first. */
        char c2 = (i + 1 < len) ? source[i + 1] : '\0';
        TokType two = TOK_EOF;
        if (c == '=' && c2 == '=') two = TOK_EQEQ;
        else if (c == '!' && c2 == '=') two = TOK_NEQ;
        else if (c == '<' && c2 == '=') two = TOK_LE;
        else if (c == '>' && c2 == '=') two = TOK_GE;
        else if (c == '&' && c2 == '&') two = TOK_AMPAMP;
        else if (c == '|' && c2 == '|') two = TOK_PIPEPIPE;
        else if (c == '*' && c2 == '*') two = TOK_STARSTAR;
        else if (c == '<' && c2 == '<') two = TOK_SHL;
        else if (c == '>' && c2 == '>') two = TOK_SHR;
        else if (c == '-' && c2 == '>') two = TOK_ARROW;
        if (two != TOK_EOF) {
            push_tok(&out, two, line);
            i += 2;
            continue;
        }

        TokType one = TOK_EOF;
        switch (c) {
        case ';': one = TOK_SEMI; break;
        case ',': one = TOK_COMMA; break;
        case ':': one = TOK_COLON; break;
        case '(': one = TOK_LPAREN; break;
        case ')': one = TOK_RPAREN; break;
        case '[': one = TOK_LBRACKET; break;
        case ']': one = TOK_RBRACKET; break;
        case '{': one = TOK_LBRACE; break;
        case '}': one = TOK_RBRACE; break;
        case '+': one = TOK_PLUS; break;
        case '-': one = TOK_MINUS; break;
        case '*': one = TOK_STAR; break;
        case '/': one = TOK_SLASH; break;
        case '%': one = TOK_PERCENT; break;
        case '^': one = TOK_CARET; break;
        case '&': one = TOK_AMP; break;
        case '|': one = TOK_PIPE; break;
        case '~': one = TOK_TILDE; break;
        case '!': one = TOK_BANG; break;
        case '<': one = TOK_LT; break;
        case '>': one = TOK_GT; break;
        case '=': one = TOK_ASSIGN; break;
        case '?': one = TOK_QUESTION; break;
        default: break;
        }
        if (one == TOK_EOF) {
            Buf bad;
            buf_init(&bad);
            if (c >= 0x80) {
                uint32_t ucp;
                size_t p = i;
                if (utf8_decode(source, len, &p, &ucp)) {
                    buf_append_codepoint(&bad, ucp);
                    i = p;
                } else {
                    buf_append(&bad, source + i, 1);
                    i++;
                }
            } else {
                buf_append_char(&bad, (char)c);
                i++;
            }
            size_t blen = 0;
            char *bs = buf_take(&bad, &blen);
            lex_raise(&lc, line, 0, "unexpected character '%s'", bs);
        }
        push_tok(&out, one, line);
        i++;
    }

    push_tok(&out, TOK_EOF, line);
    *tokens = out.items;
    *count = out.count;
    err->line = 0;
    err->incomplete = 0;
    err->message[0] = '\0';
    return 0;
}
