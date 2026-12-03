"""Tiny S-expression reader/writer for KiCad files."""
import re

TOKEN = re.compile(r'\s*(?:(\()|(\))|("(?:[^"\\]|\\.)*")|([^\s()"]+))', re.S)


class Sym(str):
    """An unquoted atom."""


def parse(text):
    stack, cur = [], []
    for m in TOKEN.finditer(text):
        o, c, q, a = m.groups()
        if o:
            stack.append(cur); cur = []
        elif c:
            done = cur; cur = stack.pop(); cur.append(done)
        elif q is not None:
            cur.append(q[1:-1].replace('\\"', '"').replace("\\\\", "\\"))
        elif a is not None:
            cur.append(Sym(a))
    return cur[0] if len(cur) == 1 else cur


def dump(x, ind=0):
    if isinstance(x, list):
        if not x:
            return "()"
        simple = all(not isinstance(e, list) for e in x)
        if simple and len(x) < 12:
            return "(" + " ".join(dump(e) for e in x) + ")"
        out = "(" + dump(x[0])
        for e in x[1:]:
            if isinstance(e, list):
                out += "\n" + "\t" * (ind + 1) + dump(e, ind + 1)
            else:
                out += " " + dump(e)
        return out + "\n" + "\t" * ind + ")"
    if isinstance(x, Sym):
        return str(x)
    if isinstance(x, bool):
        return "yes" if x else "no"
    if isinstance(x, (int, float)):
        r = round(x, 4)
        return str(int(r)) if r == int(r) else repr(r)
    return '"' + str(x).replace("\\", "\\\\").replace('"', '\\"') + '"'


def find(x, key):
    return [e for e in x if isinstance(e, list) and e and e[0] == key]


def first(x, key):
    f = find(x, key)
    return f[0] if f else None


SYMDIR = "/Users/andy/Applications/KiCad/KiCad.app/Contents/SharedSupport/symbols"
_cache = {}


def lib(name, path=None):
    if name not in _cache:
        _cache[name] = parse(open(path or f"{SYMDIR}/{name}.kicad_sym").read())
    return _cache[name]


def symbol(libname, sym, path=None):
    """Return the symbol s-expr, resolving `extends`."""
    L = lib(libname, path)
    for s in find(L, "symbol"):
        if s[1] == sym:
            ext = first(s, "extends")
            if ext:
                base = [e for e in symbol(libname, ext[1], path)]
                base = [base[0], sym] + [e for e in base[2:] if not (isinstance(e, list) and e[0] == "property")]
                props = find(s, "property")
                base[2:2] = props
                # rename units
                out = []
                for e in base:
                    if isinstance(e, list) and e[0] == "symbol":
                        e = [e[0], e[1].replace(ext[1] + "_", sym + "_", 1)] + e[2:]
                    out.append(e)
                return out
            return s
    raise KeyError(f"{libname}:{sym}")


def pins(sym):
    """[(number, name, x, y, rot, length, type, unit)] for every pin."""
    out = []
    for sub in find(sym, "symbol"):
        unit = int(sub[1].rsplit("_", 2)[-2])
        for p in find(sub, "pin"):
            at = first(p, "at"); ln = first(p, "length")
            out.append((first(p, "number")[1], first(p, "name")[1],
                        float(at[1]), float(at[2]), float(at[3]) if len(at) > 3 else 0.0,
                        float(ln[1]), str(p[1]), unit))
    return out
