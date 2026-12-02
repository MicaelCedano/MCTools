"""Genera src/core/unitables.rs con las tablas Unicode que usa Python
(str.isalnum, str.isdecimal, str.isdigit, str.isspace) para que la versión
Rust reproduzca exactamente el comportamiento de las expresiones regulares y
funciones de cadena de la versión original."""
import sys


def ranges(pred):
    out, start, end = [], None, None
    for cp in range(0x110000):
        if pred(chr(cp)):
            if start is None:
                start = cp
            end = cp
        elif start is not None:
            out.append((start, end))
            start = None
    if start is not None:
        out.append((start, end))
    return out


def emit(name, rs):
    body = ",\n".join("    (0x%X, 0x%X)" % r for r in rs)
    return f"pub static {name}: &[(u32, u32)] = &[\n{body},\n];\n"


src = [
    "// Archivo generado por tools/gen_unicode_tables.py (Python %s). No editar a mano.\n"
    % sys.version.split()[0]
]
src.append(emit("ALNUM", ranges(str.isalnum)))
src.append(emit("DECIMAL", ranges(str.isdecimal)))
src.append(emit("DIGIT", ranges(str.isdigit)))
src.append(emit("SPACE", ranges(str.isspace)))
open(sys.argv[1], "w", encoding="utf-8").write("\n".join(src))
