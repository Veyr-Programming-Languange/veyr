// VEYR prototype runtime support library.
// Linked into every native executable produced by veyrc. The functions here
// implement primitive I/O, string operations, automatic heap management for
// aggregate values, and panic/assert handling.

#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern void veyr_main(void);
extern void veyr_init(void);

void veyr_panic(const char *message);

static int veyr_argc = 0;
static char **veyr_argv = NULL;
static char *veyr_stack_base = NULL;

// --- Automatic memory management -------------------------------------------
//
// Every heap value (strings, structs, enums, file contents) is allocated
// through veyr_alloc. The collector is a conservative mark-sweep tracing GC:
// it scans the C stack, spilled registers, and registered static roots
// (global groups) for anything that looks like a pointer into the heap. A
// block is freed only when no such pointer exists, so reference cycles are
// collected and VEYR code never manages memory by hand. This is the Stage0
// bootstrap runtime; the final VEYR runtime can adopt a more precise scheme.

typedef struct VeyrBlock {
    struct VeyrBlock *next;
    // Payload size; the low bit doubles as the mark flag (sizes are even).
    size_t size_mark;
} VeyrBlock;

#define VEYR_HEADER ((size_t)sizeof(VeyrBlock))
#define VEYR_MARK ((size_t)1)
#define VEYR_SIZE(b) ((b)->size_mark & ~VEYR_MARK)
#define VEYR_MIN_THRESHOLD ((size_t)8 * 1024 * 1024)

static VeyrBlock *veyr_blocks = NULL;
static size_t veyr_heap_bytes = 0;
static size_t veyr_threshold = VEYR_MIN_THRESHOLD;
static size_t veyr_collections = 0;

static VeyrBlock **veyr_sorted = NULL;
static size_t veyr_sorted_len = 0;
static size_t veyr_sorted_cap = 0;
static VeyrBlock **veyr_marks = NULL;
static size_t veyr_marks_len = 0;
static size_t veyr_marks_cap = 0;

typedef struct VeyrRoot {
    void *start;
    size_t size;
} VeyrRoot;

static VeyrRoot *veyr_roots = NULL;
static size_t veyr_roots_len = 0;
static size_t veyr_roots_cap = 0;

static void *veyr_xrealloc(void *ptr, size_t size) {
    void *out = realloc(ptr, size);
    if (out == NULL) {
        fflush(stdout);
        fputs("error: VEYR runtime out of memory\n", stderr);
        abort();
    }
    return out;
}

// Static storage that may hold heap pointers (global groups). Registered by
// generated code before any group initializer runs.
void veyr_gc_add_root(void *start, int64_t size) {
    if (size <= 0) {
        return;
    }
    if (veyr_roots_len == veyr_roots_cap) {
        veyr_roots_cap = veyr_roots_cap == 0 ? 8 : veyr_roots_cap * 2;
        veyr_roots = (VeyrRoot *)veyr_xrealloc(
            veyr_roots, veyr_roots_cap * sizeof(VeyrRoot));
    }
    veyr_roots[veyr_roots_len].start = start;
    veyr_roots[veyr_roots_len].size = (size_t)size;
    veyr_roots_len++;
}

static int veyr_block_cmp(const void *a, const void *b) {
    const VeyrBlock *ba = *(const VeyrBlock *const *)a;
    const VeyrBlock *bb = *(const VeyrBlock *const *)b;
    return ba < bb ? -1 : (ba > bb ? 1 : 0);
}

static void veyr_sort_blocks(void) {
    size_t n = 0;
    VeyrBlock *block;
    for (block = veyr_blocks; block != NULL; block = block->next) {
        n++;
    }
    if (n > veyr_sorted_cap) {
        veyr_sorted_cap = n;
        veyr_sorted = (VeyrBlock **)veyr_xrealloc(
            veyr_sorted, veyr_sorted_cap * sizeof(VeyrBlock *));
    }
    size_t i = 0;
    for (block = veyr_blocks; block != NULL; block = block->next) {
        veyr_sorted[i++] = block;
    }
    veyr_sorted_len = n;
    qsort(veyr_sorted, n, sizeof(VeyrBlock *), veyr_block_cmp);
}

// Find the heap block containing `addr` (interior pointers included).
static VeyrBlock *veyr_find_block(void *addr) {
    char *target = (char *)addr;
    size_t lo = 0;
    size_t hi = veyr_sorted_len;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        VeyrBlock *block = veyr_sorted[mid];
        char *start = (char *)block + VEYR_HEADER;
        if (target < start) {
            hi = mid;
        } else if (target >= start + VEYR_SIZE(block)) {
            lo = mid + 1;
        } else {
            return block;
        }
    }
    return NULL;
}

static void veyr_mark_candidate(void *candidate) {
    if (candidate == NULL || ((uintptr_t)candidate & (sizeof(void *) - 1)) != 0) {
        return;
    }
    VeyrBlock *block = veyr_find_block(candidate);
    if (block == NULL || (block->size_mark & VEYR_MARK) != 0) {
        return;
    }
    block->size_mark |= VEYR_MARK;
    if (veyr_marks_len == veyr_marks_cap) {
        veyr_marks_cap = veyr_marks_cap == 0 ? 64 : veyr_marks_cap * 2;
        veyr_marks = (VeyrBlock **)veyr_xrealloc(
            veyr_marks, veyr_marks_cap * sizeof(VeyrBlock *));
    }
    veyr_marks[veyr_marks_len++] = block;
}

static void veyr_scan_range(const void *start, size_t size) {
    // Align the scan start down to a word boundary: pointers are word-aligned,
    // so a misaligned start would miss them and the collector could free a
    // still-referenced block.
    uintptr_t begin = (uintptr_t)start & ~(uintptr_t)(sizeof(void *) - 1);
    uintptr_t end = (uintptr_t)start + size;
    const char *bytes = (const char *)begin;
    size_t span = end > begin ? (size_t)(end - begin) : 0;
    size_t i = 0;
    for (; i + sizeof(void *) <= span; i += sizeof(void *)) {
        void *candidate;
        memcpy(&candidate, bytes + i, sizeof(candidate));
        veyr_mark_candidate(candidate);
    }
}

static void veyr_gc_collect(void) {
    jmp_buf registers;
    if (setjmp(registers) != 0) {
        return;
    }
    char marker;
    veyr_sort_blocks();

    // Roots: spilled registers, the C stack, and static group storage.
    veyr_scan_range(&registers, sizeof(registers));
    char *here = &marker;
    char *base = veyr_stack_base;
    if (base != NULL) {
        char *lo = here < base ? here : base;
        char *hi = here < base ? base : here;
        veyr_scan_range(lo, (size_t)(hi - lo));
    }
    for (size_t i = 0; i < veyr_roots_len; i++) {
        veyr_scan_range(veyr_roots[i].start, veyr_roots[i].size);
    }

    // Transitive closure over reachable blocks.
    while (veyr_marks_len > 0) {
        VeyrBlock *block = veyr_marks[--veyr_marks_len];
        veyr_scan_range((char *)block + VEYR_HEADER, VEYR_SIZE(block));
    }

    // Sweep: free unmarked blocks, clear marks on survivors.
    VeyrBlock **link = &veyr_blocks;
    while (*link != NULL) {
        VeyrBlock *block = *link;
        if ((block->size_mark & VEYR_MARK) != 0) {
            block->size_mark &= ~VEYR_MARK;
            link = &block->next;
        } else {
            *link = block->next;
            veyr_heap_bytes -= VEYR_SIZE(block);
            free(block);
        }
    }

    veyr_collections++;
    veyr_threshold = veyr_heap_bytes * 2;
    if (veyr_threshold < VEYR_MIN_THRESHOLD) {
        veyr_threshold = VEYR_MIN_THRESHOLD;
    }
}

void *veyr_alloc(int64_t size) {
    size_t n = size > 0 ? (size_t)size : 1;
    // Keep payload sizes 8-byte aligned so the low bit is free for the mark.
    n = (n + 7) & ~(size_t)7;
    if (veyr_heap_bytes + n >= veyr_threshold) {
        veyr_gc_collect();
    }
    VeyrBlock *block = (VeyrBlock *)malloc(VEYR_HEADER + n);
    if (block == NULL) {
        veyr_gc_collect();
        block = (VeyrBlock *)malloc(VEYR_HEADER + n);
    }
    if (block == NULL) {
        fflush(stdout);
        fputs("error: VEYR runtime out of memory\n", stderr);
        abort();
    }
    block->next = veyr_blocks;
    block->size_mark = n;
    veyr_blocks = block;
    veyr_heap_bytes += n;
    void *payload = (char *)block + VEYR_HEADER;
    memset(payload, 0, n);
    return payload;
}

static void veyr_gc_report(void) {
    if (getenv("VEYR_GC_STATS") != NULL) {
        fprintf(
            stderr,
            "gc: collections=%zu live=%zu threshold=%zu\n",
            veyr_collections,
            veyr_heap_bytes,
            veyr_threshold);
    }
}

static char *veyr_dup_cstr(const char *s) {
    size_t n = strlen(s) + 1;
    char *out = (char *)veyr_alloc((int64_t)n);
    memcpy(out, s, n);
    return out;
}

const char *veyr_read_file(const char *path) {
    if (path == NULL) path = "";
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        veyr_panic("failed to open file for reading");
    }
    if (fseek(file, 0, SEEK_END) != 0) {
        fclose(file);
        veyr_panic("failed to read file");
    }
    long size = ftell(file);
    if (size < 0 || fseek(file, 0, SEEK_SET) != 0) {
        fclose(file);
        veyr_panic("failed to read file");
    }
    char *out = (char *)veyr_alloc((int64_t)size + 1);
    size_t got = size == 0 ? 0 : fread(out, 1, (size_t)size, file);
    if (got != (size_t)size || ferror(file)) {
        fclose(file);
        veyr_panic("failed to read file");
    }
    fclose(file);
    out[size] = '\0';
    if (size > 0 && memchr(out, '\0', (size_t)size) != NULL) {
        veyr_panic("file contains NUL byte");
    }
    return out;
}

void veyr_write_file(const char *path, const char *contents) {
    if (path == NULL) path = "";
    if (contents == NULL) contents = "";
    FILE *file = fopen(path, "wb");
    if (file == NULL) {
        veyr_panic("failed to open file for writing");
    }
    size_t len = strlen(contents);
    if (len > 0 && fwrite(contents, 1, len, file) != len) {
        fclose(file);
        veyr_panic("failed to write file");
    }
    if (fclose(file) != 0) {
        veyr_panic("failed to close file after writing");
    }
}

int64_t veyr_arg_count(void) {
    return veyr_argc > 0 ? (int64_t)(veyr_argc - 1) : 0;
}

const char *veyr_arg(int64_t index) {
    if (index < 0 || index >= veyr_arg_count() || veyr_argv == NULL) {
        veyr_panic("argument index out of range");
    }
    return veyr_dup_cstr(veyr_argv[index + 1]);
}

int64_t veyr_byte_at(const char *s, int64_t index) {
    if (s == NULL) s = "";
    int64_t len = (int64_t)strlen(s);
    if (index < 0 || index >= len) {
        veyr_panic("byte index out of range");
    }
    return (int64_t)(unsigned char)s[index];
}

const char *veyr_slice(const char *s, int64_t start, int64_t end) {
    if (s == NULL) s = "";
    int64_t len = (int64_t)strlen(s);
    if (start < 0 || end < start || end > len) {
        veyr_panic("slice range out of bounds");
    }
    int64_t n = end - start;
    char *out = (char *)veyr_alloc(n + 1);
    if (n > 0) memcpy(out, s + start, (size_t)n);
    out[n] = '\0';
    return out;
}

const char *veyr_byte_to_string(int64_t value) {
    if (value < 1 || value > 255) {
        veyr_panic("byte value out of range");
    }
    char *out = (char *)veyr_alloc(2);
    out[0] = (char)(unsigned char)value;
    out[1] = '\0';
    return out;
}

// --- Growable lists --------------------------------------------------------
//
// A `List<T>` is a heap handle holding a length, capacity, and a GC-managed
// data buffer of 64-bit slots. Sema guarantees that only values with a
// runtime representation are stored, and codegen widens/narrows Bool and
// bitcasts Float into the slot representation.

typedef struct VeyrList {
    int64_t len;
    int64_t cap;
    int64_t *data;
} VeyrList;

void *veyr_list_new(void) {
    return veyr_alloc((int64_t)sizeof(VeyrList));
}

static VeyrList *veyr_list_of(void *list) {
    if (list == NULL) {
        veyr_panic("list is null");
    }
    return (VeyrList *)list;
}

void veyr_list_push(void *list, int64_t value) {
    VeyrList *l = veyr_list_of(list);
    if (l->len == l->cap) {
        int64_t cap = l->cap == 0 ? 4 : l->cap * 2;
        int64_t *data = (int64_t *)veyr_alloc(cap * (int64_t)sizeof(int64_t));
        if (l->len > 0) {
            memcpy(data, l->data, (size_t)(l->len * (int64_t)sizeof(int64_t)));
        }
        l->data = data;
        l->cap = cap;
    }
    l->data[l->len++] = value;
}

int64_t veyr_list_get(void *list, int64_t index) {
    VeyrList *l = veyr_list_of(list);
    if (index < 0 || index >= l->len) {
        veyr_panic("list index out of range");
    }
    return l->data[index];
}

void veyr_list_set(void *list, int64_t index, int64_t value) {
    VeyrList *l = veyr_list_of(list);
    if (index < 0 || index >= l->len) {
        veyr_panic("list index out of range");
    }
    l->data[index] = value;
}

int64_t veyr_list_len(void *list) {
    return veyr_list_of(list)->len;
}

int64_t veyr_list_pop(void *list) {
    VeyrList *l = veyr_list_of(list);
    if (l->len == 0) {
        veyr_panic("pop from empty list");
    }
    return l->data[--l->len];
}

const char *veyr_list_join(void *list) {
    VeyrList *l = veyr_list_of(list);
    size_t total = 1;
    for (int64_t i = 0; i < l->len; i++) {
        const char *s = (const char *)l->data[i];
        total += s != NULL ? strlen(s) : 0;
    }
    char *out = (char *)veyr_alloc((int64_t)total);
    size_t at = 0;
    for (int64_t i = 0; i < l->len; i++) {
        const char *s = (const char *)l->data[i];
        if (s == NULL) {
            continue;
        }
        size_t n = strlen(s);
        memcpy(out + at, s, n);
        at += n;
    }
    out[at] = '\0';
    return out;
}

void veyr_print_i64(int64_t value) {
    printf("%lld", (long long)value);
}

void veyr_println_i64(int64_t value) {
    printf("%lld\n", (long long)value);
}

void veyr_print_f64(double value) {
    printf("%.15g", value);
}

void veyr_println_f64(double value) {
    printf("%.15g\n", value);
}

void veyr_print_bool(uint8_t value) {
    fputs(value ? "true" : "false", stdout);
}

void veyr_println_bool(uint8_t value) {
    fputs(value ? "true\n" : "false\n", stdout);
}

void veyr_print_str(const char *value) {
    fputs(value != NULL ? value : "(null)", stdout);
}

void veyr_println_str(const char *value) {
    fputs(value != NULL ? value : "(null)", stdout);
    fputc('\n', stdout);
}

int64_t veyr_len_str(const char *value) {
    return (int64_t)strlen(value != NULL ? value : "");
}

const char *veyr_concat_str(const char *a, const char *b) {
    if (a == NULL) a = "";
    if (b == NULL) b = "";
    size_t la = strlen(a);
    size_t lb = strlen(b);
    char *out = (char *)veyr_alloc((int64_t)(la + lb + 1));
    memcpy(out, a, la);
    memcpy(out + la, b, lb + 1);
    return out;
}

uint8_t veyr_streq(const char *a, const char *b) {
    if (a == NULL) a = "";
    if (b == NULL) b = "";
    return strcmp(a, b) == 0 ? 1 : 0;
}

const char *veyr_to_string_i64(int64_t value) {
    char buf[32];
    snprintf(buf, sizeof(buf), "%lld", (long long)value);
    return veyr_dup_cstr(buf);
}

const char *veyr_to_string_f64(double value) {
    char buf[64];
    snprintf(buf, sizeof(buf), "%.15g", value);
    return veyr_dup_cstr(buf);
}

const char *veyr_to_string_bool(uint8_t value) {
    return value ? "true" : "false";
}

void veyr_panic(const char *message) {
    fflush(stdout);
    fprintf(stderr, "panic: %s\n", message != NULL ? message : "(null)");
    abort();
}

void veyr_assert(uint8_t condition) {
    if (!condition) {
        fflush(stdout);
        fputs("assertion failed\n", stderr);
        abort();
    }
}

int64_t veyr_f64_bits(double value) {
    int64_t bits = 0;
    memcpy(&bits, &value, sizeof(bits));
    return bits;
}

double veyr_f64_from_bits(int64_t bits) {
    double value = 0.0;
    memcpy(&value, &bits, sizeof(value));
    return value;
}

int main(int argc, char **argv) {
    char stack_base;
    veyr_stack_base = &stack_base;
    veyr_argc = argc;
    veyr_argv = argv;
    veyr_init();
    veyr_main();
    veyr_gc_report();
    return 0;
}
