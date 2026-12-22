Pipeline = provider(fields = ["steps"])

def ordered(dependencies, step):
    steps = {}
    for dep in dependencies:
        for item in dep:
            steps[item] = True
    if step:
        steps[step] = True
    return steps.keys()

def _pipeline(ctx):
    steps = ordered([d[Pipeline].steps for d in ctx.attrs.deps], ctx.attrs.step)
    return [
        DefaultInfo(),
        Pipeline(steps = steps),
        RunInfo(args = cmd_args(["bash", ctx.attrs.driver] + steps)),
    ]

_pipeline_rule = rule(
    impl = _pipeline,
    attrs = {
        "deps": attrs.list(attrs.dep(providers = [Pipeline]), default = []),
        "driver": attrs.source(),
        "step": attrs.string(default = ""),
    },
)

def pipeline(name, step = "", deps = []):
    _pipeline_rule(name = name, step = step, deps = deps, driver = "ci/run.sh")
