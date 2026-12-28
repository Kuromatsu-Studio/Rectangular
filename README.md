The type checker will report a mismatch on something like it will be fixed it another time
```rect
let x: u32 = 11
let a = 1 + 2 + x
```

Generic function bodies aren't checked against T, so a mistake inside one can get through like if u write
```rect
let id = fn(T: type, x: T) : T -> true
id(i32)
```

The type checker is silent on this, so it will be fixed later
```


PS: All the files that are in *.rect are from my random tests you can properly integrate them into the test frame work if you want but they are good examples of the behaviors of the type_checker
