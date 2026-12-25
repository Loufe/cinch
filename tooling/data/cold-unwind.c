/* Capture one real stack at the first opaque mix call in a fallback. */
#include <inttypes.h>
#include <stdio.h>
#include <unwind.h>

static _Unwind_Reason_Code frame(struct _Unwind_Context *context, void *unused) {
    (void)unused;
    fprintf(stderr, "cold-pc=%" PRIxPTR "\n", (uintptr_t)_Unwind_GetIP(context));
    return _URC_NO_REASON;
}

extern int64_t real_mix(int64_t, int64_t) __asm__("__real_fixture/provider.mix");
int64_t wrap_mix(int64_t, int64_t) __asm__("__wrap_fixture/provider.mix");
int64_t wrap_mix(int64_t input, int64_t salt) {
    static int seen;
    if (!seen++) _Unwind_Backtrace(frame, NULL);
    return real_mix(input, salt);
}
