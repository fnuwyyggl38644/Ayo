#include "ayo.h"
#include <locale.h>
#include <signal.h>
#include <unistd.h>

/* ------------------------------------------------------------------------- */
/* File input                                                                */
/* ------------------------------------------------------------------------- */

static int read_whole_file(const char *path, Buf *out, char **error)
{
    *error = NULL;
    FILE *f = fopen(path, "rb");
    if (!f) {
        Buf msg;
        buf_init(&msg);
        buf_appendf(&msg, "cannot read '%s': %s", path, strerror(errno));
        *error = buf_take(&msg, NULL);
        return 0;
    }
    char chunk[8192];
    for (;;) {
        size_t n = fread(chunk, 1, sizeof(chunk), f);
        if (n) buf_append(out, chunk, n);
        if (n < sizeof(chunk)) {
            if (ferror(f)) {
                int e = errno;
                fclose(f);
                Buf msg;
                buf_init(&msg);
                buf_appendf(&msg, "cannot read '%s': %s", path, strerror(e));
                *error = buf_take(&msg, NULL);
                return 0;
            }
            break;
        }
    }
    fclose(f);
    if (!out->data) buf_append(out, "", 0);
    if (memchr(out->data, '\0', out->len)) {
        Buf msg;
        buf_init(&msg);
        buf_appendf(&msg, "cannot read '%s': source contains a NUL byte", path);
        *error = buf_take(&msg, NULL);
        return 0;
    }
    if (!utf8_valid(out->data, out->len)) {
        Buf msg;
        buf_init(&msg);
        buf_appendf(&msg, "cannot read '%s': source is not valid UTF-8", path);
        *error = buf_take(&msg, NULL);
        return 0;
    }
    return 1;
}

/* ------------------------------------------------------------------------- */
/* Diagnostics and single-chunk execution                                    */
/* ------------------------------------------------------------------------- */

static void report_parse_error(const ParseError *err)
{
    int line = err->line > 0 ? err->line : 1;
    fprintf(stderr, "Ayo error [line %d]: %s\n", line,
            err->message[0] ? err->message : "syntax error");
}

static void report_runtime_error(const Runtime *rt)
{
    int line = rt->err_line > 0 ? rt->err_line : 1;
    fprintf(stderr, "Ayo error [line %d]: %s\n", line,
            rt->err_msg[0] ? rt->err_msg : "runtime error");
}

/* Parse and run one source chunk. Returns 0 on success. */
static int execute_source(Runtime *rt, const char *source, int echo_expr)
{
    ParseError pe;
    Program *program = parse_source(source, &pe);
    if (!program) {
        report_parse_error(&pe);
        return 1;
    }
    if (runtime_run_program(rt, program, echo_expr) != 0) {
        report_runtime_error(rt);
        return 1;
    }
    return 0;
}

static int check_source(const char *source)
{
    ParseError pe;
    Program *program = parse_source(source, &pe);
    if (!program) {
        report_parse_error(&pe);
        return 1;
    }
    return 0;
}

static int run_file(Runtime *rt, const char *path)
{
    Buf source;
    buf_init(&source);
    char *err = NULL;
    if (!read_whole_file(path, &source, &err)) {
        fprintf(stderr, "ayo: %s\n", err);
        free(err);
        buf_free(&source);
        return 1;
    }
    int status = execute_source(rt, source.data, 0);
    buf_free(&source);
    return status;
}

static int check_file(const char *path)
{
    Buf source;
    buf_init(&source);
    char *err = NULL;
    if (!read_whole_file(path, &source, &err)) {
        fprintf(stderr, "ayo: %s\n", err);
        free(err);
        buf_free(&source);
        return 1;
    }
    int status = check_source(source.data);
    buf_free(&source);
    return status;
}

/* ------------------------------------------------------------------------- */
/* Interactive REPL                                                          */
/* ------------------------------------------------------------------------- */

static void sigint_handler(int sig)
{
    (void)sig;
    ayo_interrupted = 1;
}

static void repl_help(void)
{
    printf(
        "Interactive commands:\n"
        "  :help           show this help\n"
        "  :load FILE      execute FILE in the current session\n"
        "  :reset          clear variables and restore the initial environment\n"
        "  :quit, :q       leave the interpreter (Ctrl-D also works)\n"
        "\n"
        "Enter statements or expressions on one or more lines.  A blank line is\n"
        "ignored, and an unfinished block or expression continues with the\n"
        "`...> ` prompt.  Expression results are printed immediately.\n"
        "Multi-line strings are not allowed; close every string on its own line.\n"
        "Ctrl-C cancels the current input or a running evaluation.\n");
}

static char *trim_in_place(char *s)
{
    while (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n') s++;
    size_t n = strlen(s);
    while (n > 0 && (s[n - 1] == ' ' || s[n - 1] == '\t' || s[n - 1] == '\r' ||
                     s[n - 1] == '\n')) {
        s[--n] = '\0';
    }
    return s;
}

/* Returns 1 when the REPL should exit. Sets *error for a failed command. */
static int repl_command(char *line, Runtime *rt, int *error)
{
    char *p = line;
    while (*p == ' ' || *p == '\t') p++;
    if (*p != ':') return 0;
    char *cmd = ++p;
    while (*cmd == ' ' || *cmd == '\t') cmd++;
    char *rest = cmd;
    while (*rest && *rest != ' ' && *rest != '\t' && *rest != '\r' && *rest != '\n') rest++;
    if (*rest) {
        *rest++ = '\0';
        rest = trim_in_place(rest);
    }

    if (strcmp(cmd, "quit") == 0 || strcmp(cmd, "q") == 0 ||
        strcmp(cmd, "exit") == 0) {
        return 1;
    }
    if (strcmp(cmd, "help") == 0 || strcmp(cmd, "h") == 0) {
        repl_help();
        return 0;
    }
    if (strcmp(cmd, "reset") == 0) {
        runtime_reset(rt);
        puts("Session cleared.");
        return 0;
    }
    if (strcmp(cmd, "load") == 0) {
        if (*rest == '\0') {
            fputs("usage: :load FILE\n", stderr);
            *error = 1;
        } else {
            if (run_file(rt, rest) != 0) *error = 1;
        }
        return 0;
    }
    fprintf(stderr, "unknown command ':%s' (try :help)\n", cmd);
    *error = 1;
    return 0;
}

static int run_repl(Runtime *rt)
{
    int interactive = isatty(STDIN_FILENO) != 0;
    struct sigaction old_int;
    int installed = 0;
    if (interactive) {
        struct sigaction sa;
        memset(&sa, 0, sizeof(sa));
        sa.sa_handler = sigint_handler;
        sigemptyset(&sa.sa_mask);
        sa.sa_flags = 0;
        if (sigaction(SIGINT, &sa, &old_int) == 0) installed = 1;
        printf("Ayo C %s — interactive interpreter\n", AYO_VERSION);
        puts("Type Ayo expressions, or :help for commands. Ctrl-D exits.");
    }

    Buf input;
    buf_init(&input);
    char *line = NULL;
    size_t line_cap = 0;
    int quit = 0;
    int had_error = 0;

    while (!quit) {
        if (interactive) {
            fputs(input.len ? "...> " : "ayo> ", stdout);
            fflush(stdout);
        }
        errno = 0;
        ssize_t got = getline(&line, &line_cap, stdin);
        if (got < 0) {
            if (ferror(stdin) && errno == EINTR) {
                ayo_interrupted = 0;
                clearerr(stdin);
                if (interactive) fputc('\n', stdout);
                buf_clear(&input);
                continue;
            }
            if (input.len) {
                /* Do not pretend an unfinished construct was valid. */
                ParseError pe;
                Program *program = parse_source(input.data, &pe);
                if (!program) {
                    had_error = 1;
                    if (pe.incomplete) {
                        fprintf(stderr, "Ayo error [line %d]: incomplete input\n",
                                pe.line > 0 ? pe.line : 1);
                    } else {
                        report_parse_error(&pe);
                    }
                }
            }
            break;
        }

        if (input.len == 0) {
            char *trimmed = line;
            while (*trimmed == ' ' || *trimmed == '\t') trimmed++;
            if (*trimmed == '\0' || *trimmed == '\r' || *trimmed == '\n') continue;
            /* Commands are accepted only between complete chunks. */
            if (*trimmed == ':') {
                char *copy = xstrdup(trimmed);
                int command_error = 0;
                quit = repl_command(copy, rt, &command_error);
                if (command_error) had_error = 1;
                free(copy);
                if (!quit) fflush(stdout);
                continue;
            }
        }

        buf_append(&input, line, (size_t)got);
        ParseError pe;
        Program *program = parse_source(input.data, &pe);
        if (!program) {
            if (pe.incomplete) continue;
            report_parse_error(&pe);
            had_error = 1;
            buf_clear(&input);
            continue;
        }
        if (program->body.count == 0) {
            buf_clear(&input);
            continue;
        }
        if (runtime_run_program(rt, program, 1) != 0) {
            report_runtime_error(rt);
            had_error = 1;
        }
        fflush(stdout);
        buf_clear(&input);
    }

    free(line);
    buf_free(&input);
    if (installed) sigaction(SIGINT, &old_int, NULL);
    if (interactive) printf("\n");
    return (!interactive && had_error) ? 1 : 0;
}

/* ------------------------------------------------------------------------- */
/* CLI                                                                       */
/* ------------------------------------------------------------------------- */

static void print_help(void)
{
    printf(
        "Ayo %s — C implementation of the Ayo language\n"
        "\n"
        "Usage:\n"
        "  ayo                    start the interactive interpreter (REPL)\n"
        "  ayo run FILE           execute an Ayo source file\n"
        "  ayo eval 'SOURCE'      execute source text\n"
        "  ayo check FILE         parse FILE without executing it\n"
        "  ayo --help             show this help\n"
        "  ayo --version          show the version\n"
        "\n"
        "With no arguments and a terminal on standard input, ayo starts a REPL.\n"
        "The REPL keeps definitions between inputs, accepts multi-line blocks,\n"
        "and prints the values of top-level expressions. The executable is a\n"
        "native Mach-O/ELF binary: no host script or embedded engine is used.\n"
        "\n"
        "Example:\n"
        "  ayo eval 'tẹjade(expect(die(6) + die(6)))'   # 7\n"
        "  ayo run 后端语言/示例/recursion.ayo\n",
        AYO_VERSION);
}

static int usage_error(const char *message)
{
    fprintf(stderr, "ayo: %s\n", message);
    fputs("Try 'ayo --help' for usage.\n", stderr);
    return 2;
}

int main(int argc, char **argv)
{
    /* Make Unicode case conversion and wide-character classification work
       for Yorùbá identifiers even when the caller did not set a locale. */
    if (!setlocale(LC_CTYPE, "")) {
        if (!setlocale(LC_CTYPE, "en_US.UTF-8")) setlocale(LC_CTYPE, "UTF-8");
    }

    if (argc < 2) {
        Runtime *rt = runtime_new();
        int status = run_repl(rt);
        return status;
    }

    const char *cmd = argv[1];
    /* Older Finder launches may append a process-serial-number argument.
       Treat that exactly like the no-argument interactive launch. */
    if (argc == 2 && strncmp(cmd, "-psn_", 5) == 0) {
        Runtime *rt = runtime_new();
        return run_repl(rt);
    }
    if (strcmp(cmd, "--help") == 0 || strcmp(cmd, "-h") == 0 ||
        strcmp(cmd, "help") == 0) {
        print_help();
        return 0;
    }
    if (strcmp(cmd, "--version") == 0 || strcmp(cmd, "-V") == 0) {
        printf("Ayo C %s\n", AYO_VERSION);
        return 0;
    }
    if (strcmp(cmd, "repl") == 0) {
        if (argc != 2) return usage_error("repl takes no arguments");
        Runtime *rt = runtime_new();
        return run_repl(rt);
    }
    if (strcmp(cmd, "run") == 0) {
        if (argc < 3) return usage_error("run needs a FILE");
        Runtime *rt = runtime_new();
        return run_file(rt, argv[2]);
    }
    if (strcmp(cmd, "check") == 0) {
        if (argc < 3) return usage_error("check needs a FILE");
        return check_file(argv[2]);
    }
    if (strcmp(cmd, "eval") == 0) {
        if (argc < 3) return usage_error("eval needs SOURCE");
        Buf source;
        buf_init(&source);
        for (int i = 2; i < argc; i++) {
            if (i > 2) buf_append_char(&source, ' ');
            buf_append_cstr(&source, argv[i]);
        }
        Runtime *rt = runtime_new();
        int status = execute_source(rt, source.data, 0);
        buf_free(&source);
        return status;
    }

    return usage_error("unknown command (try --help)");
}
