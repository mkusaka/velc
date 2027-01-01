"""Small lexical helpers for source checks (not a Rust name resolver)."""
import re

LEXEMES = re.compile(
    r'//[^\n]*|/\*|\b(?:b|c)?r(?P<hash>#{0,255})".*?"(?P=hash)|'
    r'"(?:[^"\\]|\\.)*"|\'(?:[^\'\\\n]|\\(?:u\{[\da-fA-F_]+\}|x[\da-fA-F]{2}|.))\'',
    re.S,
)
COMMENT = re.compile(r'/\*|\*/')


def mask(text, literals=True):
    """Hide comments and optionally literals, preserving offsets and newlines."""
    out, at = [], 0
    while match := LEXEMES.search(text, at):
        start, end = match.span()
        token = match[0]
        if token == "/*":
            depth = 1
            for delimiter in COMMENT.finditer(text, end):
                depth += 1 if delimiter[0] == "/*" else -1
                if not depth:
                    end = delimiter.end()
                    break
            else:
                end = len(text)
        out.append(text[at:start])
        if token.startswith(("//", "/*")) or literals:
            out.append(re.sub(r"[^\n]", " " if token.startswith(("//", "/*")) else "@", text[start:end]))
        else:
            out.append(text[start:end])
        at = end
    return "".join([*out, text[at:]])


def block_end(code, start):
    """End offset of a balanced token group, or None if its end is not known."""
    stack = []
    for match in re.finditer(r"[(){}\[\]]", code[start:]):
        token = match[0]
        if token in "({[":
            stack.append(token)
        elif not stack or "({[".index(stack.pop()) != ")}]".index(token):
            return None
        if not stack:
            return start + match.end()
    return None
