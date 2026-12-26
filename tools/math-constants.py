#!/usr/bin/env python3
"""Computes the constants in crates/gcompat/src/math/constants.rs from series.

Usage: tools/math-constants.py > crates/gcompat/src/math/constants.rs"""
from math import isqrt

W = 17100  # working bits


def atan_inv(n, w):
    """atan(1/n) as an integer scaled by 2^w."""
    t = (1 << w) // n
    s, k, sign = t, 3, -1
    while t:
        t //= n * n
        s += sign * (t // k)
        k += 2
        sign = -sign
    return s


def pi(w):
    g = w + 64
    return 4 * (4 * atan_inv(5, g) - atan_inv(239, g)) >> 64


def pi_check(w):
    g = w + 64
    return 4 * (2 * atan_inv(3, g) + atan_inv(7, g)) >> 64


def atanh_inv(n, w):
    t = (1 << w) // n
    s, k = t, 3
    while t:
        t //= n * n
        s += t // k
        k += 2
    return s


def ln2(w):
    return 2 * atanh_inv(3, w + 64) >> 64


def ln10(w):
    return (3 * ln2(w + 64) + 2 * atanh_inv(9, w + 64)) >> 64


def ln(x, w):
    """ln of x / 2^w, for x near one, by the atanh series."""
    one = 1 << w
    z = ((x - one) << w) // (x + one)
    z2, t, s, k = z * z >> w, z, 0, 1
    while t:
        s += t // k
        t = t * z2 >> w
        k += 2
    return 2 * s


def euler(w):
    """Brent and McMillan: gamma = A/B - ln n."""
    g = w + 128
    n = 1 << 8
    a = -8 * ln2(g)
    b = 1 << g
    s, v, k = a, b, 1
    while abs(a) > 1 or b > 1:
        b = b * n * n // (k * k)
        a = (a * n * n // k + b) // k
        s += a
        v += b
        k += 1
    return (s << g) // v >> 128


def limbs(v, n):
    return [v >> 64 * i & (1 << 64) - 1 for i in range(n)]


def big(name, doc, v, w):
    """v / 2^w as mantissa and exponent."""
    e = v.bit_length() - w
    m = v >> (v.bit_length() - 257)
    m = m + 1 >> 1
    body = ", ".join(f"0x{x:016x}" for x in limbs(m, 4))
    print(f"/// {doc}\npub const {name}: Big = Big {{ neg: false, e: {e}, m: [{body}] }};")


w = 512
p = pi(w)
assert abs(p - pi_check(w)) < 1 << 8
long = pi(W)
assert long >> W - 256 == p >> 256
print("//! Written by `tools/math-constants.py`; do not edit.\n\nuse super::big::Big;\n")
big("PI", "pi", p, w)
big("LN_2", "ln 2", ln2(w), w)
big("LN_10", "ln 10", ln10(w), w)
big("EULER", "the Euler-Mascheroni constant", euler(w), w)
q = p >> 1  # pi/2 = 1.57
big("HALF_LN_2PI", "ln(2 pi) / 2", (ln(q, w) + 2 * ln2(w)) >> 1, w)
two_over_pi = (1 << 2 * W + 1) // long
n = 264
t = two_over_pi >> W - 64 * n
print(f"\n/// The first {64 * n} bits of 2/pi, highest word first.\n#[rustfmt::skip]\npub static TWO_OVER_PI: [u64; {n}] = [")
words = limbs(t, n)[::-1]
for i in range(0, n, 6):
    print("\t" + " ".join(f"0x{x:016x}," for x in words[i : i + 6]))
print("];")
