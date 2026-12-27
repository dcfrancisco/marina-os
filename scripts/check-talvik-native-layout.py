#!/usr/bin/env python3
"""Compare Talvik's repr(C) layouts to the pinned headers without loading a library."""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PIN = "e4b6c8ca6a6e8da70248da30709e897e7cc8615e"
TYPES = {
    "ModelParams": "llama_model_params",
    "ContextParams": "llama_context_params",
    "Batch": "llama_batch",
    "ChatMessage": "llama_chat_message",
    "SamplerChainParams": "llama_sampler_chain_params",
    "MtmdContextParams": "mtmd_context_params",
    "MtmdInputText": "mtmd_input_text",
}


def run(args):
    return subprocess.check_output(args, text=True, timeout=20)


def compare(source, cc, rustc):
    for ref in ("HEAD", "refs/tags/b12060"):
        revision = run(["git", "-C", source, "rev-parse", "--verify", ref + "^{commit}"]).strip()
        if revision != PIN:
            raise ValueError(f"{ref} does not resolve to the verified b12060 revision")
    # Ignore object/build files, while requiring the checked headers to come
    # from the pinned tree. The probe does not execute upstream scripts.
    run(["git", "-C", source, "diff", "--quiet", PIN, "--", "include", "ggml/include", "tools/mtmd"])

    rust = (ROOT / "runtime/adapters/llama-cpp/sys/src/lib.rs").read_text(encoding="utf-8")
    definitions = ["use std::ffi::{c_char, c_void};",
                   "fn width<T>(_: *const T) -> usize { std::mem::size_of::<T>() }"]
    c_rows = []
    rust_rows = []
    count = 0
    for rust_name, c_name in TYPES.items():
        match = re.search(rf"(?ms)^#\[repr\(C\)\]\n(?:#\[derive[^\n]*\]\n)?"
                          rf"struct {rust_name} \{{\n(.*?)^\}}", rust)
        if not match:
            raise ValueError(f"Rust repr(C) declaration not found: {rust_name}")
        definitions.append(match[0])
        c_rows.append(f'printf("{rust_name} %zu %zu\\n", sizeof(struct {c_name}), _Alignof(struct {c_name}));')
        rust_rows.append(f'println!("{rust_name} {{}} {{}}", std::mem::size_of::<{rust_name}>(), std::mem::align_of::<{rust_name}>());')
        rust_rows.append(f"let value = std::mem::MaybeUninit::<{rust_name}>::uninit();")
        for field in re.findall(r"(?m)^    (\w+):", match[1]):
            label = f"{rust_name}.{field}"
            c_rows.append(f'printf("{label} %zu %zu\\n", offsetof(struct {c_name}, {field}), sizeof(((struct {c_name} *) 0)->{field}));')
            rust_rows.append(f'println!("{label} {{}} {{}}", std::mem::offset_of!({rust_name}, {field}), '
                             f'width(unsafe {{ std::ptr::addr_of!((*value.as_ptr()).{field}) }}));')
            count += 1

    with tempfile.TemporaryDirectory(prefix="talvik-native-layout-") as temp:
        work = Path(temp)
        c_file = work / "layout.c"
        rust_file = work / "layout.rs"
        c_file.write_text(
            '#include <stddef.h>\n#include <stdio.h>\n#include "llama.h"\n#include "mtmd.h"\n'
            '_Static_assert(LLAMA_SPLIT_MODE_LAYER == 1, "layer split mode");\n'
            'int main(void) {\n' + "\n".join(c_rows) + "\nreturn 0;\n}\n",
            encoding="utf-8",
        )
        rust_file.write_text("\n".join(definitions + ["fn main() {"] + rust_rows + ["}"]), encoding="utf-8")
        c_exe, rust_exe = work / "layout-c", work / "layout-rust"
        subprocess.run([cc, "-std=c11", "-Werror", *(
            f"-I{source / directory}" for directory in ("include", "ggml/include", "tools/mtmd")
        ), c_file, "-o", c_exe], check=True, timeout=20)
        subprocess.run([rustc, "--edition=2021", rust_file, "-o", rust_exe], check=True, timeout=20)
        c_result = run([c_exe]).splitlines()
        rust_result = run([rust_exe]).splitlines()
        if c_result != rust_result:
            for c_line, rust_line in zip(c_result, rust_result):
                if c_line != rust_line:
                    print(f"C {c_line} | Rust {rust_line}")
            raise ValueError("C and Rust layout results differ")
    print(f"b12060 {PIN}: {len(TYPES)} structs and {count} field offsets/sizes match on this host")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--rustc", default="rustc")
    args = parser.parse_args()
    try:
        compare(args.source.resolve(strict=True), args.cc, args.rustc)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
