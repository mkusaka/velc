"""Check bulk-conversion contracts with the verifier's mutant runner."""
import platform
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "verification"))
import mutants

if __name__ == "__main__":
    mutants.ROWS = [
        ("mb", "lib.rs", "target", "if d.addr()==0 {0} else {n}", "if d.addr()==0 {0} else {n.saturating_sub(1)}"),
        ("mb", "lib.rs", "ascii_word", "let r=w&0x8080_8080_8080_8080==0;", "let r=w&0x0080_8080_8080_8080==0;"),
        ("mb", "lib.rs", "decode", "*word=pack(p);", "*word=0;"),
        ("mb", "lib.rs", "decode", "        if p.left==0 {\n            *word=0;\n            return (err(),0);",
         "        if p.left==0 {\n            *word=1;\n            return (err(),0);"),
        ("mb", "lib.rs", "decode", "return (4,last.v);", "return (4,last.v.wrapping_add(1));"),
        ("mb", "lib.rs", "decode", "return (if c!=0 {1} else {0},unit(c));",
         "return (if c!=0 {1} else {0},if c<128 {unit(c)} else {c as u32});"),
        ("mb", "lib.rs", "run", "    (used,made)", "    (used,if COUNTING {0} else {made})"),
        ("mb", "lib.rs", "widen", "if !COUNTING&&i==n {\n                *next=p.address(0);",
         "if !COUNTING&&i==n {\n                *next=null();"),
        ("mb", "lib.rs", "widen", "return src.slice().len();", "return src.slice().len().wrapping_sub(1);"),
        ("mb", "lib.rs", "widen_part", "*next=p.address(bytes);", "*next=p.address(0);"),
        ("mb", "lib.rs", "encode", "Some(b)=>([b,0,0,0],1)", "Some(b)=>([b,0,0,0],if c==0 {1} else {2})"),
        ("mb", "lib.rs", "narrow", "            i+=1;\n            src.advance(1);", "            i+=if counting {2} else {1};\n            src.advance(1);"),
        ("mb", "lib.rs", "narrow", "*next=src.address(0);\n            }\n            return err();",
         "*next=src.address(1);\n            }\n            return err();"),
        ("mb", "lib.rs", "narrow", "if k>n-i {", "if k>n-i || n-i>=4 {"),
        ("mb", "lib.rs", "narrow", "assert(written(to.all(),i+1));\n            }\n            return i;",
         "assert(written(to.all(),i+1));\n            }\n            return if counting {i} else {i.saturating_sub(1)};"),
        ("mb", "lib.rs", "narrow_part", "        i+=n;", "        i+=if counting {1} else {n};"),
        ("mb", "lib.rs", "narrow_part", "*next=src.address(0);\n                }\n                return err();",
         "*next=src.address(1);\n                }\n                return err();"),
        ("mb", "lib.rs", "narrow_part", "if i==bytes {", "if i==bytes || bytes-i>=4 {"),
        ("mb", "lib.rs", "narrow_part", "*next=null();\n            }\n            return i;",
         "*next=null();\n            }\n            return if counting {i} else {i.saturating_sub(1)};"),
    ]
    if platform.machine() == "x86_64":
        mutants.ROWS += [
            ("mb", "lib.rs", "four", "Some(p.v)", "Some(p.v.wrapping_add(1))"),
            ("mb", "lib.rs", "widen", "if ascii_text(data) {return data.len();}",
             "if ascii_text(data) {return data.len().saturating_sub(1);}"),
            ("mb", "lib.rs", "run_bytes", "if c==0 {return i;}", "if c==0 || c==255 {return i;}"),
            ("mb", "lib.rs", "run_bytes", "to.set(from+i,unit(c) as i32);", "to.set(from+i,c as i32);"),
            ("mb", "lib.rs", "ascii4", "if d==0||d>=128", "if d==0"),
            ("mb", "lib.rs", "ascii4", "to.set(at+1,b as i32);", "to.set(at+1,a as i32);"),
        ]
    sys.exit(mutants.main())
