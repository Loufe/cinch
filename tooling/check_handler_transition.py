"""Mutation tests for the handler entry emitted by the selected Cinch frontend."""
import os
import re
from statistics import median
import subprocess
import sys
import time

from validate_handler_transition import Invalid, compare, require, within_budget


def private_copy(body):
    # Reuse the emitted layout and immortal closure operands. The copy
    # dies before the original frame becomes observable.
    seed = re.search(r'^  %\w+ = call i64 @"Tuple.2@OO".*$', body, re.M)
    allocation = seed or re.search(
        r'^  %\w+ = call ptr @cinch\.typed\.alloc\.ctor\.16.*?'
        r'^  %\w+ = ptrtoint ptr %\w+ to i64$', body, re.M | re.S)
    require(allocation, "missing handler frame")
    chunk = allocation[0]
    names = re.findall(r"^  (%\w+) = ", chunk, re.M)
    clone = re.sub(r"%\w+", lambda m: m[0] + ".copy" if m[0] in names else m[0], chunk)
    drop = "cinch.rc.drop.obj" if seed else "cinch.typed.rc.drop"
    return body.replace(chunk, f"{clone}\n  call void @{drop}(i64 {names[-1]}.copy)\n{chunk}", 1)


def simplify_edge(body):
    """Fold one unconditional edge in raw alloca-based IR."""
    require(" phi " not in body, "expected pre-promotion entry")
    # Merge a single-predecessor fall-through block if available.
    for jump in re.finditer(r"^  br label %(\w+)\n\1:\n", body, re.M):
        if len(re.findall(rf"label %{jump[1]}\b", body)) == 1:
            return body[:jump.start()] + body[jump.end():]
    # Otherwise bypass an empty forwarding block.
    jump = re.search(r"^(\w+):\n  br label %(\w+)\n", body, re.M)
    require(jump and jump[1] != "entry", "missing forwarding block")
    return re.sub(rf"label %{jump[1]}\b", f"label %{jump[2]}", body.replace(jump[0], ""))


def check(ir, symbol):
    header = rf'^define i64 @"?{re.escape(symbol)}"?\(.*?^}}'
    opt = os.getenv("CINCH_TRANSITION_OPT")
    if opt:
        residual = subprocess.run([opt, "-passes=mem2reg", "-S", "-o", "-", "-"],
                                  input=ir, text=True, capture_output=True, check=True).stdout
    else:
        residual = re.sub(header, lambda m: simplify_edge(m[0]), ir, flags=re.M | re.S)
    require(residual != ir, "expected a rewrite")
    entry = re.search(header, residual, re.M | re.S)
    require(entry, "missing residual handler")

    def rewrite(body):
        require(body != entry[0], "mutation did not match")
        candidate = residual[:entry.start()] + body + residual[entry.end():]
        if opt:
            subprocess.run([opt, "-passes=verify", "-disable-output", "-"],
                           input=candidate, text=True, check=True)
        return candidate

    def reject(body, reason):
        candidate = rewrite(body)
        try:
            compare(ir, candidate, symbol)
        except Invalid as error:
            require(reason in str(error), f"unexpected rejection: {error}")
        else:
            raise AssertionError(f"expected {reason}")

    samples = []
    for _ in range(9):
        start = time.perf_counter_ns()
        require(compare(ir, residual, symbol) == (0, 0, 0), "unexpected cost")
        samples.append(time.perf_counter_ns() - start)
    # Keep every return operand unchanged, including on the corrupt path.
    body = entry[0]
    reject(re.sub(r"^  call void @cinch\.(typed\.rc\.drop|rc\.drop\.obj)\(i64 %\w+\)$",
                  r"\g<0>\n\g<0>", body, count=1, flags=re.M), "dead or unknown frame")
    reject(re.sub(r'(@"?(?:cinch_ev_push|cinch\.runtime\.evPush)"?\([^,]+, i64 )-?\d+',
                  r"\g<1>0", body, count=1), "semantic mismatch")
    closures = re.findall(r"^  %\w+ = (ptrtoint ptr getelementptr inbounds .* to i64)$", body, re.M)
    require(len(closures) == 2, "expected a pair of static fields")
    reject(body.replace(closures[1], closures[0]), "semantic mismatch")
    reject(body.replace("ret i64 0", "ret i64 1", 1), "semantic mismatch")
    cycle = "br label %cycle\ncycle:\n  br label %cycle"
    reject(body.replace("ret i64 0", cycle, 1), "cyclic handler boundary")
    costs = compare(ir, rewrite(private_copy(body)), symbol)
    require(not within_budget(costs) and costs == (16, 16, 16), "expected private allocation on every outcome")
    print(f"{symbol} {'mem2reg' if opt else 'edge fold'} related, median {median(samples)/1e6:.2f} ms, "
          f"rejected double drop, wrong scope, field and result, private bytes {costs}")


if __name__ == "__main__":
    check(sys.stdin.read(), sys.argv[1])
