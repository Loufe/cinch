declare ptr @malloc(i64)
declare void @opaque()
define void @separate(i1 %flag) {
start:
  br i1 %flag, label %report, label %ok
report:
  call void @adapter()
  br label %bad
bad:
  ret void
ok:
  ret void
dead:
  ret void
}
define void @adapter() {
entry:
  %obj = call ptr @malloc(i64 16)
  ret void
}
define void @shared(i1 %flag) {
entry:
  call void @adapter()
  br i1 %flag, label %bad, label %ok
bad:
  ret void
ok:
  ret void
}
define void @cycled(i1 %flag, i1 %retry) {
entry:
  br i1 %flag, label %loop, label %ok
loop:
  call void @adapter()
  br i1 %retry, label %loop, label %bad
bad:
  ret void
ok:
  ret void
}
define void @unknown(i1 %flag) {
entry:
  br i1 %flag, label %bad, label %ok
bad:
  ret void
ok:
  call void @opaque()
  ret void
}
define void @reentrant(i1 %flag) {
entry:
  br i1 %flag, label %bad, label %ok
bad:
  call void @adapter()
  ret void
ok:
  call void @reentrant(i1 true)
  ret void
}
define void @several(i1 %flag, i1 %kind) {
entry:
  br i1 %flag, label %report, label %ok
report:
  call void @adapter()
  br i1 %kind, label %bad, label %other
bad:
  ret void
other:
  ret void
ok:
  ret void
}
define void @both(i1 %flag) {
entry:
  br i1 %flag, label %bad, label %ok
bad:
  call void @adapter()
  ret void
ok:
  call void @adapter()
  ret void
}
