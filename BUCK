load("//ci:pipeline.bzl", "pipeline")

pipeline(name = "website-check", step = "website-check")
pipeline(name = "website-build", step = "website-build", deps = [":website-check"])
pipeline(name = "website", step = "website-audit", deps = [":website-build"])
pipeline(name = "website-deploy", step = "website-deploy", deps = [":website"])
