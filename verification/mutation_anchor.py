"""Source anchors shared by native and source-only mutation checks."""


def unique_anchor(text, expected, start=0, end=None):
    segment = text[start:end]
    count = segment.count(expected)
    if count != 1:
        raise ValueError(f"text occurs {count} times: {expected!r}")
    return start + segment.index(expected)
