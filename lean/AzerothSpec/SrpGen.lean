/-
Golden-vector generator over the SRP6 handshake model (JEF-327, slice JEF-366).

`lake exe oracle srp` prints one JSON object per line (JSONL) to stdout.
Each line pins one SRP input to the model's output:

  {"id":0,"fn":"sha1_probe","in":{"msg":[97,98,99]},"lean":{"digest":"A999..."},"pins":[...]}

Schema notes (the Rust DRTs in
`vmangos-rs/crates/mangos-protocol/tests/srp_lean_oracle.rs` and
`vmangos-rs/crates/mangosd/tests/srp_ra_lean_oracle.rs` parse exactly
this shape; keep the three in sync):

* `"fn"` is one of `sha1_probe`, `consts`, `encode`, `pad`, `decode`,
  `hex`, `sha_pass`, `verifier`, `ephemeral`, `session`, `proof`,
  `reconnect_verify`, `challenge_pkt`, `proof_success_pkt`,
  `failure_pkts`, `ra_auth`, `soap_auth`.
* Byte lists are JSON arrays of numbers (`[186, 163, ...]`).
* Big values are UPPERCASE hex strings with no padding and `"0"` for
  zero (exactly `bn_to_hex` shape).
* Usernames, passwords, and reconnect logins travel as raw byte arrays
  (UTF-8 for text), so no JSON string ever needs escaping.
* `"pins"` lists branch-inventory tags; the Rust tests require every
  inventoried pin to be hit at least once.
* Every vector in this file carries a Rust verdict: the DRTs check
  verdict agreement on all of them. Definitions whose Rust logic is
  inline in socket handlers with no callable unit (`dbGate`
  composition, `reconnectGuard`, the proof-step orchestration, the
  reconnect challenge packet, the wrong-password `build > 6005` arm,
  the `forcedRandomValue` VALUE math) carry no vectors here; their
  `agent-docs/spec-mapping.md` DRT cells say so honestly (the CBT-18
  precedent), and every unit they call IS diffed.
* `session`/`proof` vectors also echo the `u`/`S` intermediates the
  Rust side keeps private: `K`/`M1`/`M2` agreement validates those
  echoes transitively (a wrong `u` gives a wrong `S` gives a wrong
  `K`), the combat-echo precedent.

SHA-1 discipline: the model (`AzerothSpec.Srp`) takes SHA-1 as an
oracle argument and needs no real hash. THIS file instantiates that
argument with `sha1Real`, a from-spec pure Lean SHA-1 (FIPS 180-4:
padding with 0x80 + 64-bit big-endian bit length, 80 rounds). The
`sha1_probe` family (empty, "abc", the 55/56/64-byte padding
boundaries, the 112-byte FIPS vector) diffs `sha1Real` directly
against the Rust `sha1` crate, and every hashed family below
cross-checks it again end to end. The emitter was additionally
validated against Python `hashlib` on every emitted digest during
development (scratch script, not checked in).

Hex-string boundary: the model takes nibble lists as given; the
`hex` family classifies RAW strings here (`hexStringToNibbles`:
nonempty + all chars in `0-9a-fA-F`, else failure). That
classification is emitter-side and deliberately trivial; the Rust
test compares both the verdict and the value against `bn_from_hex`,
so any disagreement fails loudly instead of drifting.

Byte-order boundaries covered: zero/empty/minimal feeds, padded
widths 0/1/2/4/16/20/32/33/40/64, `A` in {0, 1, N-1, N, N+1, 2N, 3N}
in minimal AND padded encodings, overlong `A` with trailing zeros,
31-byte salts, 1-byte salts, zero salts, `K`/`M1` with trailing zero
bytes (feed-strip knife-edges), 31-byte `S` (interleave pad path),
trailing-zero reconnect `R1`, and SHA-1 input totals across the
55/56/57-byte padding boundary.

Named divergences (never smoothed): USER3 (`verifier` id with
`dash_v`): Lean and Rust agree on the minimal-feed value while the
dashboard's recorded verifier used its padded 32-byte feed — the
dashboard-side defect documented at P-SRP-7. The Rust test asserts
the inequality trips (a silent fix on either side fails the suite).
Non-ASCII `sha_pass` vectors pin Rust's full-Unicode uppercase bytes
(EXC-SRP-1 stays named: C++ lifts Latin only); padded/lowercase
stored hex and garbage-salt compute-through in `ra_auth`/`soap_auth`
pin the Rust integer-compare side of EXC-SRP-5/EXC-SRP-2.
-/

import AzerothSpec.Srp
import AzerothSpec.Gen

namespace AzerothSpec.SrpGen

open AzerothSpec.Srp
open AzerothSpec.Gen

/-! ## Real SHA-1 (FIPS 180-4), the boundary oracle instantiation -/

/-- 2^32: every word below is reduced into range after each op. -/
def mask32 : Nat := 2 ^ 32

/-- Addition mod 2^32. -/
def add32 (a b : Nat) : Nat := (a + b) % mask32

/-- Rotate left within 32 bits (inputs below 2^32). -/
def rotl32 (x n : Nat) : Nat :=
  ((x * 2 ^ n) % mask32 + x / 2 ^ (32 - n)) % mask32

/-- 32-bit complement (inputs below 2^32). -/
def not32 (x : Nat) : Nat := Nat.xor x (mask32 - 1)

/-- The round function `f(t,B,C,D)`. -/
def sha1F (t b c d : Nat) : Nat :=
  if t < 20 then ((b &&& c) ||| (not32 b &&& d))
  else if t < 40 then Nat.xor (Nat.xor b c) d
  else if t < 60 then ((b &&& c) ||| (b &&& d) ||| (c &&& d))
  else Nat.xor (Nat.xor b c) d

/-- The round constant `K(t)`. -/
def sha1K (t : Nat) : Nat :=
  if t < 20 then 0x5A827999
  else if t < 40 then 0x6ED9EBA1
  else if t < 60 then 0x8F1BBCDC
  else 0xCA62C1D6

/-- One SHA-1 round: `(a,b,c,d,e)` and `(t, w)` to the next state. -/
def sha1Step : (Nat × Nat × Nat × Nat × Nat) → (Nat × Nat)
    → (Nat × Nat × Nat × Nat × Nat)
  | (a, b, c, d, e), (t, w) =>
    let temp :=
      add32 (add32 (add32 (add32 (rotl32 a 5) (sha1F t b c d)) e)
        (sha1K t)) w
    (temp, a, rotl32 b 30, c, d)

/-- Big-endian 32-bit word at byte offset `o` (bytes masked to 8 bits). -/
def wordOfBe (blk : List Nat) (o : Nat) : Nat :=
  ((getByte blk o) % 256) * 2 ^ 24 + ((getByte blk (o + 1)) % 256) * 2 ^ 16
    + ((getByte blk (o + 2)) % 256) * 2 ^ 8 + ((getByte blk (o + 3)) % 256)

/-- Compress one 64-byte block into the five-word chain value. -/
def sha1Block (h : List Nat) (blk : List Nat) : List Nat :=
  let w16 := (List.range 16).map fun i => wordOfBe blk (4 * i)
  let w80 :=
    (List.range 64).foldl (fun ws j =>
      let i := j + 16
      ws ++ [rotl32
        (Nat.xor (Nat.xor ws[i - 3]! ws[i - 8]!)
          (Nat.xor ws[i - 14]! ws[i - 16]!)) 1]) w16
  let (a, b, c, d, e) :=
    ((List.range 80).zip w80).foldl sha1Step
      (h[0]!, h[1]!, h[2]!, h[3]!, h[4]!)
  [add32 h[0]! a, add32 h[1]! b, add32 h[2]! c, add32 h[3]! d,
    add32 h[4]! e]

/-- Merkle-Damgard padding: `0x80`, zeros to length 56 mod 64, then
the 64-bit big-endian bit length. -/
def sha1Pad (msg : List Nat) : List Nat :=
  let zeros := (56 + 64 - (msg.length + 1) % 64) % 64
  let bitlen := 8 * msg.length
  let lenBytes :=
    (List.range 8).map fun i => bitlen / 256 ^ (7 - i) % 256
  msg ++ [0x80] ++ List.replicate zeros 0 ++ lenBytes

/-- Real SHA-1 over a byte list, as 20 digest bytes. This is the
function the vectors below pass as the model's `sha1` argument. -/
def sha1Real (msg : List Nat) : List Nat :=
  let bytes := msg.map fun b => b % 256
  let padded := sha1Pad bytes
  let h :=
    (List.range (padded.length / 64)).foldl (fun h i =>
      sha1Block h ((padded.drop (i * 64)).take 64))
      [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0]
  h.flatMap fun w => (List.range 4).map fun i => w / 256 ^ (3 - i) % 256

/-! ## JSON + hex-boundary helpers -/

def jArr (xs : List String) : String :=
  "[" ++ joinWith "," xs ++ "]"

def jBytes (bs : List Nat) : String :=
  jArr (bs.map toString)

def jPins (pins : List String) : String :=
  jArr (pins.map jStr)

/-- One hex digit, uppercase (the `bn_to_hex` alphabet). -/
def nibbleChar (n : Nat) : Char :=
  "0123456789ABCDEF".toList[n % 16]!

/-- Uppercase unpadded hex of a value (`bn_to_hex` shape, `"0"`). -/
def hexOfNat (n : Nat) : String :=
  String.ofList ((toHexNibbles n).map nibbleChar)

/-- Uppercase hex of raw bytes, two digits each (20 bytes always give
40 characters). -/
def hexOfBytes (bs : List Nat) : String :=
  String.ofList ((bytesToHexNibbles bs).map nibbleChar)

/-- ASCII bytes of a string (test names only; non-ASCII vectors use
explicit byte arrays). -/
def bytesOfAscii (s : String) : List Nat :=
  s.toList.map Char.toNat

/-- The `hex` family classifier: nonempty source text over
`0-9a-fA-F` in text order, else `none`. Emitter-side (see the module
doc); the Rust test diffs verdict and value against `bn_from_hex`. -/
def hexStringToNibbles (s : String) : Option (List Nat) :=
  if s.isEmpty then none
  else
    let ds := s.toList.map fun c =>
      let n := c.toNat
      if 48 ≤ n ∧ n ≤ 57 then some (n - 48)
      else if 65 ≤ n ∧ n ≤ 70 then some (n - 55)
      else if 97 ≤ n ∧ n ≤ 102 then some (n - 87)
      else none
    ds.foldr (fun d acc =>
      match d, acc with
      | some d, some ns => some (d :: ns)
      | _, _ => none) (some [])

/-- Parse a hex input the way the model sees it, failing closed to
zero exactly like the Rust call sites under test. -/
def natOfHexInput (s : String) : Nat :=
  hexOrZero (hexStringToNibbles s)

/-! ## `sha1_probe`: the boundary hash itself, padding included -/

def sha1ProbeCases : List (List Nat × List String) :=
  [([], ["sha1-empty"]),
    (bytesOfAscii "abc", ["sha1-abc"]),
    (List.replicate 55 97, ["sha1-pad55"]),
    (List.replicate 56 97, ["sha1-pad56"]),
    (List.replicate 64 97, ["sha1-pad64"]),
    (bytesOfAscii
      "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
      ["sha1-fips2"])]

def sha1ProbePayloads : List (String × String × String × List String) :=
  sha1ProbeCases.map fun (msg, pins) =>
    ("sha1_probe", jObj [("msg", jBytes msg)],
      jObj [("digest", jStr (hexOfBytes (sha1Real msg)))], pins)

/-! ## `consts`: N, g, sizes, challenge bytes, command/result bytes -/

def constsPayloads : List (String × String × String × List String) :=
  [("consts", jObj [("which", jStr "srp")],
    jObj [("n_hex", jStr (hexOfNat primeN)),
      ("g", toString generatorG), ("salt_bytes", toString saltBytes)],
    ["const-n", "const-g", "const-saltbytes"]),
   ("consts", jObj [("which", jStr "wire")],
    jObj [("version_challenge", jBytes versionChallenge),
      ("cmd", jArr [toString cmdLogonChallenge, toString cmdLogonProof,
        toString cmdReconnectChallenge, toString cmdReconnectProof]),
      ("result",
        jObj [("success", toString wowSuccess),
          ("unknown", toString wowFailUnknownAccount),
          ("version", toString wowFailVersionInvalid),
          ("noaccess", toString wowFailFailNoaccess)]),
      ("propass", toString accountFlagPropass)],
    ["const-vc", "const-cmd", "const-result", "const-propass"])]

/-! ## `encode` / `pad` / `decode`: P-SRP-1/2/3 byte boundaries -/

def encodeCases : List (Nat × String) :=
  [(0, "enc-zero"), (1, "enc-1"), (255, "enc-255"), (256, "enc-256"),
    (258, "enc-258"), (0x1234, "enc-1234"),
    (2 ^ 32 - 1, "enc-u32max"), (2 ^ 32, "enc-u32max1"),
    (primeN - 1, "enc-nminus1"), (primeN, "enc-n"),
    (primeN + 1, "enc-nplus1"), (2 * primeN, "enc-2n")]

def encodePayloads : List (String × String × String × List String) :=
  encodeCases.map fun (v, tag) =>
    ("encode", jObj [("v", jStr (hexOfNat v))],
      jObj [("min", jBytes (toBytesLe v))], [tag])

def padCases : List (Nat × Nat × List String) :=
  [(0, 0, ["pad-0-0"]), (0, 1, ["pad-0-1"]), (0, 32, ["pad-0-32"]),
    (1, 1, ["pad-exact"]), (255, 1, ["pad-exact"]),
    (256, 2, ["pad-exact"]), (256, 3, ["pad-grow"]),
    (258, 2, ["pad-exact"]), (primeN, 32, ["pad-n32"]),
    (primeN, 33, ["pad-n33"]), (primeN + 1, 32, ["pad-n1-32"]),
    (2 ^ 32 - 1, 4, ["pad-u32max"]), (2 ^ 32, 4, ["pad-u32max1"]),
    (2 ^ 32, 5, ["pad-grow"]), (2 * primeN, 32, ["pad-2n32"]),
    (2 * primeN, 64, ["pad-2n64"]), (1, 40, ["pad-k40"]),
    (0x1234, 2, ["pad-exact"]), (0x1234, 3, ["pad-grow"])]

def padPayloads : List (String × String × String × List String) :=
  padCases.map fun (v, w, pins) =>
    ("pad", jObj [("v", jStr (hexOfNat v)), ("width", toString w)],
      jObj [("bytes", jBytes (toBytesLePadded v w))], pins)

def decodeCases : List (List Nat × List String) :=
  [([], ["dec-empty"]), ([0], ["dec-zero1"]),
    ([0, 0], ["dec-zero2"]), ([1], ["dec-1"]), ([255], ["dec-255"]),
    ([0, 1], ["dec-256"]), ([2, 1], ["dec-258"]),
    (List.replicate 32 0, ["dec-zero32"]),
    ([5, 0, 0, 0], ["dec-trail0"]),
    (toBytesLe primeN, ["dec-n"]),
    (toBytesLe primeN ++ [0], ["dec-n-trail0"]),
    (toBytesLe (2 * primeN), ["dec-2n"])]

def decodePayloads : List (String × String × String × List String) :=
  decodeCases.map fun (bs, pins) =>
    ("decode", jObj [("bytes", jBytes bs)],
      jObj [("v", jStr (hexOfNat (fromBytesLe bs)))], pins)

/-! ## `hex`: P-SRP-4 text boundary, canonical and otherwise -/

def hexCases : List String :=
  ["0", "00", "0000AB", "ab", "AB", "aBc9",
    "894B645E89E1535BBDAD5B8B290650530801B18EBFBF5E8FAB3C82872A3E9BB7",
    "894b645e89e1535bbdad5b8b290650530801b18ebfbf5e8fab3c82872a3e9bb7",
    "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
    "", "ZZ", "0x12", "12 34", "12G4", "G", " "]

def hexPayload (s : String) : (String × String × String × List String) :=
  let parsed := hexStringToNibbles s
  let lean :=
    match parseHex parsed with
    | some v => jObj [("parsed", jBool true),
        ("value", jStr (hexOfNat v))]
    | none => jObj [("parsed", jBool false)]
  let tag :=
    if parsed.isSome then
      if s.toList.any fun c =>
          decide (97 ≤ c.toNat ∧ c.toNat ≤ 102) then
        "hex-lower"
      else if s.toList.headD 'x' == '0' && decide (1 < s.length) then
        "hex-padded"
      else "hex-canonical"
    else "hex-fail"
  ("hex", jObj [("text", jStr s)], lean, [tag])

def hexPayloads : List (String × String × String × List String) :=
  hexCases.map hexPayload

/-! ## Shared credential fixtures (the 5 `srp_golden` pairs + USER3) -/

/-- One credential row: raw + already-uppercased bytes (the model
takes uppercasing as given; the Rust test asserts the baked upper
bytes equal `to_uppercase`, pinning EXC-SRP-1's mapping loudly). -/
structure CredRow where
  user : List Nat
  pass : List Nat
  userUpper : List Nat
  passUpper : List Nat
  saltHex : String
  tag : String

def credTestUser : CredRow :=
  ⟨bytesOfAscii "TESTUSER", bytesOfAscii "password123",
    bytesOfAscii "TESTUSER", bytesOfAscii "PASSWORD123",
    "ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789",
    "testuser"⟩

def credAdminGM : CredRow :=
  ⟨bytesOfAscii "AdminGM", bytesOfAscii "shortpw",
    bytesOfAscii "ADMINGM", bytesOfAscii "SHORTPW",
    "DEADBEEFDEADBEEFDEADBEEFDEADBEEFDEADBEEFDEADBEEFDEADBEEFDEADBEEF",
    "admingm"⟩

def credAB : CredRow :=
  ⟨bytesOfAscii "a", bytesOfAscii "b",
    bytesOfAscii "A", bytesOfAscii "B",
    "FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF",
    "ab"⟩

def credLong : CredRow :=
  ⟨bytesOfAscii "LONGUSERNAME0123456789",
    bytesOfAscii "correct horse battery staple",
    bytesOfAscii "LONGUSERNAME0123456789",
    bytesOfAscii "CORRECT HORSE BATTERY STAPLE",
    "1234567890ABCDEF1234567890ABCDEF1234567890ABCDEF1234567890ABCDEF",
    "long"⟩

def credRustTest : CredRow :=
  ⟨bytesOfAscii "RUSTTEST", bytesOfAscii "Phase0!golden",
    bytesOfAscii "RUSTTEST", bytesOfAscii "PHASE0!GOLDEN",
    "00112233445566778899AABBCCDDEEFF00112233445566778899AABBCCDDEEFF",
    "rusttest"⟩

def credUser3 : CredRow :=
  ⟨bytesOfAscii "USER3", bytesOfAscii "xxxxxxxxxxxxxxxx",
    bytesOfAscii "USER3", bytesOfAscii "XXXXXXXXXXXXXXXX",
    "0000000000000000000000000000000000000000000000000000000000000001",
    "user3"⟩

def credRows : List CredRow :=
  [credTestUser, credAdminGM, credAB, credLong, credRustTest, credUser3]

/-! ## `sha_pass`: P-SRP-6 identity hashes, ASCII + non-ASCII + padding -/

/-- Non-ASCII rows as explicit UTF-8 bytes: ß (C3 9F) uppercases to
`SS`, é (C3 A9) to É (C3 89), ä/ö (C3 A4/B6) to Ä/Ö (C3 84/96),
dotless ı (C4 B1) to `I`, € (E2 82 AC) to itself. The Rust test
asserts these baked bytes equal `str::to_uppercase`, so a wrong bake
fails loudly; EXC-SRP-1 (C++ lifts Latin only) stays named. -/
def shaPassExtra : List CredRow :=
  [⟨[], [], [], [], "", "empty"⟩,
    ⟨bytesOfAscii "testuser", bytesOfAscii "password123",
      bytesOfAscii "TESTUSER", bytesOfAscii "PASSWORD123", "",
      "lower-user"⟩,
    ⟨bytesOfAscii "TESTUSER", bytesOfAscii "PASSWORD123",
      bytesOfAscii "TESTUSER", bytesOfAscii "PASSWORD123", "",
      "upper-pass"⟩,
    ⟨[115, 116, 114, 97, 195, 159, 101], bytesOfAscii "pass",
      bytesOfAscii "STRASSE", bytesOfAscii "PASS", "", "eszett"⟩,
    ⟨bytesOfAscii "user", [99, 97, 102, 195, 169],
      bytesOfAscii "USER", [67, 65, 70, 195, 137], "", "eacute"⟩,
    ⟨[195, 132, 70, 70, 73, 78],
      [112, 195, 164, 115, 115, 119, 195, 182, 114, 100],
      [195, 132, 70, 70, 73, 78],
      [80, 195, 132, 83, 83, 87, 195, 150, 82, 68], "", "umlaut"⟩,
    ⟨[68, 105, 121, 97, 114, 98, 97, 107, 196, 177],
      bytesOfAscii "pw",
      [68, 73, 89, 65, 82, 66, 65, 75, 73], bytesOfAscii "PW", "",
      "dotless-i"⟩,
    ⟨bytesOfAscii "test",
      [112, 226, 130, 172, 119],
      bytesOfAscii "TEST",
      [80, 226, 130, 172, 87], "", "euro"⟩]

/-- Padding rows: `user + ":" + pass` totals of 55/56/57/64/120 bytes
(straddling SHA-1's 56-byte padding boundary and a second block). -/
def shaPassPad : List CredRow :=
  [(26, 28, "pad55"), (27, 28, "pad56"), (28, 28, "pad57"),
    (31, 32, "pad64"), (59, 60, "pad120")].map fun (nu, np, tag) =>
    ⟨List.replicate nu 85, List.replicate np 112,
      List.replicate nu 85, List.replicate np 80, "", tag⟩

def shaPassPayload (c : CredRow) : (String × String × String × List String) :=
  ("sha_pass",
    jObj [("user", jBytes c.user), ("pass", jBytes c.pass),
      ("user_upper", jBytes c.userUpper),
      ("pass_upper", jBytes c.passUpper)],
    jObj [("digest",
      jStr (hexOfBytes (sha1Real
        (c.userUpper ++ [58] ++ c.passUpper))))],
    ["shapass-" ++ c.tag])

def shaPassPayloads : List (String × String × String × List String) :=
  (credRows ++ shaPassExtra ++ shaPassPad).map shaPassPayload

/-! ## `verifier`: P-SRP-7, goldens + identity arms + USER3 divergence -/

/-- The dashboard's recorded USER3 verifier (its padded-feed value):
the DRT asserts Rust/Lean agree with each other AND differ from this
(the padded-feed defect, P-SRP-7 OUT note). -/
def user3DashboardV : String :=
  "88188611247BB484DEB46509E0915195D1601C59064487D03DDFA659B1879BE1"

def verifierOfCred (c : CredRow) : Nat :=
  calculateVerifier sha1Real
    (some (shaPassHash sha1Real c.userUpper c.passUpper))
    (natOfHexInput c.saltHex)

def verifierCredPayload (c : CredRow)
    : (String × String × String × List String) :=
  let shaHex :=
    hexOfBytes (sha1Real (c.userUpper ++ [58] ++ c.passUpper))
  let base :=
    [("sha_hex", jStr shaHex),
      ("salt", jStr c.saltHex)]
  let (inj, pins) :=
    if c.tag == "user3" then
      (jObj (base ++ [("dash_v", jStr user3DashboardV)]),
        ["verifier-" ++ c.tag, "dash-divergence-must-trip"])
    else
      (jObj base, ["verifier-" ++ c.tag])
  ("verifier", inj,
    jObj [("v", jStr (hexOfNat (verifierOfCred c)))], pins)

/-- Fixed identities with exact byte lengths by construction
(all digits nonzero, so minimal length equals the digit count halved):
19 bytes (short copy), 21 and 32 bytes (all-zero `mDigest` arm). -/
def id19Hex : String := String.ofList (List.replicate 38 'B')
def id21Hex : String := String.ofList (List.replicate 42 'C')
def id32Hex : String := String.ofList (List.replicate 64 'E')

/-- Identity-length arms over full, short, and zero salts. A 21-byte
identity fires the all-zero `mDigest` arm on both sides; garbage
identity text parses-or-zero inside the unit (same `v` as `"0"`). -/
def verifierArmCases : List (String × String × List String) :=
  [(id19Hex, credTestUser.saltHex, ["ver-id19-sfull"]),
    (id21Hex, credTestUser.saltHex, ["ver-id21-sfull"]),
    (id32Hex, credTestUser.saltHex, ["ver-id32-sfull"]),
    ("ZZ", credTestUser.saltHex, ["ver-idgarbage-sfull"]),
    ("0", credTestUser.saltHex, ["ver-idzero-sfull"]),
    (hexOfBytes (sha1Real
      (credTestUser.userUpper ++ [58] ++ credTestUser.passUpper)),
      "1", ["ver-id20-sshort1"]),
    (hexOfBytes (sha1Real
      (credTestUser.userUpper ++ [58] ++ credTestUser.passUpper)),
      "0", ["ver-id20-szero"])]

def verifierArmPayload (shaHex saltHex : String) (pins : List String)
    : (String × String × String × List String) :=
  ("verifier",
    jObj [("sha_hex", jStr shaHex), ("salt", jStr saltHex)],
    jObj [("v", jStr (hexOfNat (calculateVerifier sha1Real
      (hexStringToNibbles shaHex) (natOfHexInput saltHex))))],
    pins)

def verifierArmPayloads : List (String × String × String × List String) :=
  verifierArmCases.map fun (shaHex, saltHex, pins) =>
    verifierArmPayload shaHex saltHex pins

def verifierPayloads : List (String × String × String × List String) :=
  credRows.map verifierCredPayload ++ verifierArmPayloads

/-! ## Shared session fixtures (TESTUSER row + `srp_golden` secrets) -/

/-- The `srp_golden.rs` injected server secret `b`. -/
def testBHex : String := "1234567890ABCDEF1234567890ABCDEF123456"

/-- The `srp_golden.rs` injected client secret `a`. -/
def testAHex : String := "FEDCBA0987654321FEDCBA0987654321FEDCBA"

def vTest : Nat := verifierOfCred credTestUser
def sTest : Nat := natOfHexInput credTestUser.saltHex
def bTest : Nat := natOfHexInput testBHex

def sessTest : Session := hostEphemeralWithB vTest sTest bTest

/-! ## `ephemeral`: P-SRP-8 host public values, injected `b` -/

def ephemeralCases : List (Nat × Nat × Nat × List String) :=
  [(vTest, sTest, bTest, ["eph-canonical"]),
    (vTest, sTest, 0, ["eph-b0"]),
    (vTest, sTest, 1, ["eph-b1"]),
    (vTest, sTest, primeN, ["eph-bN"]),
    (vTest, sTest, primeN + 1, ["eph-bN1"]),
    (0, sTest, bTest, ["eph-v0"]),
    (vTest, 0, bTest, ["eph-s0"]),
    (1, 1, 1, ["eph-tiny"])]

def ephemeralPayload (v s b : Nat) (pins : List String)
    : (String × String × String × List String) :=
  let sess := hostEphemeralWithB v s b
  ("ephemeral",
    jObj [("v", jStr (hexOfNat v)), ("s", jStr (hexOfNat s)),
      ("b", jStr (hexOfNat b))],
    jObj [("B", jStr (hexOfNat sess.publicB)),
      ("B32", jBytes (publicBBytes32 sess)),
      ("salt_wire", jBytes (saltWireBytes sess))],
    pins)

def ephemeralPayloads : List (String × String × String × List String) :=
  ephemeralCases.map fun (v, s, b, pins) => ephemeralPayload v s b pins

/-! ## `session`: P-SRP-10/11/12/13, `A` edges + key derivation -/

/-- Honest client `A = g^a mod N` for the `srp_golden` secret. -/
def aHonest : Nat :=
  modPow generatorG (natOfHexInput testAHex) primeN

/-- `A` cases: `(a_bytes, honest secret or none, pins)`. Crafted
small `A` values pin `u`'s SHA-1 input totals at 55/56/57 bytes
against the full 32-byte `B` (padding boundary through the real
pipeline); `N-1`/`N+1` pin acceptance beside the `N` rejection. -/
def sessionCases : List (List Nat × Option String × List String) :=
  [(toBytesLe aHonest, some testAHex, ["sess-honest-min"]),
    (toBytesLePadded aHonest 32, some testAHex, ["sess-honest-pad32"]),
    (toBytesLe (modPow generatorG 1 primeN), some "1", ["sess-a1"]),
    (toBytesLe (modPow generatorG 2 primeN), some "2", ["sess-a2"]),
    ([7, 0], none, ["sess-trail0"]),
    (toBytesLe (2 ^ 176), none, ["sess-pad55"]),
    (toBytesLe (2 ^ 184), none, ["sess-pad56"]),
    (toBytesLe (2 ^ 192), none, ["sess-pad57"]),
    (toBytesLe (primeN - 1), none, ["sess-nminus1"]),
    (toBytesLe (primeN + 1), none, ["sess-nplus1"]),
    ([], none, ["sess-aempty"]),
    ([0], none, ["sess-azero1"]),
    (List.replicate 32 0, none, ["sess-azero32"]),
    (toBytesLe primeN, none, ["sess-aN-min"]),
    (toBytesLePadded primeN 32, none, ["sess-aN-pad32"]),
    (toBytesLe (2 * primeN), none, ["sess-a2N"]),
    (toBytesLe (3 * primeN), none, ["sess-a3N"])]

def sessionPayload (aBytes : List Nat) (aSecret : Option String)
    (pins : List String) : (String × String × String × List String) :=
  let (sess, accepted) := calculateSessionKey sha1Real sessTest aBytes
  let base :=
    [("v", jStr (hexOfNat vTest)), ("s", jStr (hexOfNat sTest)),
      ("b", jStr (hexOfNat bTest)), ("a_bytes", jBytes aBytes)]
  let inj :=
    match aSecret with
    | some s => jObj (base ++ [("a_secret", jStr s)])
    | none => jObj base
  let lean :=
    if accepted then
      let u := scramblerU sha1Real sess.a sess.publicB
      let sVal := sessionValueS sess.a sess.v u sess.b
      jObj [("accepted", jBool true),
        ("A", jStr (hexOfNat sess.a)), ("u", jStr (hexOfNat u)),
        ("S", jStr (hexOfNat sVal)), ("K", jBytes sess.k),
        ("Khex", jStr (hexOfNat (fromBytesLe sess.k)))]
    else
      jObj [("accepted", jBool false),
        ("A", jStr (hexOfNat sess.a))]
  ("session", inj, lean, pins)

def sessionPayloads : List (String × String × String × List String) :=
  sessionCases.map fun (aBytes, aSecret, pins) =>
    sessionPayload aBytes aSecret pins

/-! ## `proof`: P-SRP-14/15/16 end-to-end, incl. knife-edges -/

/-- Full proof pipeline for an as-sent username and client secret:
`(A, session after proof step, accepted)`. -/
def runProof (username : List Nat) (a : Nat) :
    Nat × Session × Bool :=
  let bigA := modPow generatorG a primeN
  let (sess, accepted) :=
    calculateSessionKey sha1Real sessTest (toBytesLePadded bigA 32)
  (bigA, calculateProof sha1Real sess username, accepted)

def proofCases : List (List Nat × Nat × Bool × List String) :=
  [(bytesOfAscii "TESTUSER", natOfHexInput testAHex, false,
    ["proof-canonical"]),
    (bytesOfAscii "TestUser", natOfHexInput testAHex, false,
    ["proof-mixedcase-user"]),
    (bytesOfAscii "TESTUSER", 136, false, ["proof-k0-strip"]),
    (bytesOfAscii "TESTUSER", 176, false, ["proof-m0-strip"]),
    (bytesOfAscii "TESTUSER", 210, false, ["proof-sshort"]),
    (bytesOfAscii "TESTUSER", 1, false, ["proof-a1"]),
    (bytesOfAscii "TESTUSER", natOfHexInput testAHex, true,
    ["proof-canonical", "proof-mismatch"])]

def proofPayload (username : List Nat) (a : Nat) (flip : Bool)
    (pins : List String) : (String × String × String × List String) :=
  let (bigA, sess, accepted) := runProof username a
  let m1 := sess.m
  ("proof",
    jObj [("v", jStr (hexOfNat vTest)),
      ("s", jStr (hexOfNat sTest)), ("b", jStr (hexOfNat bTest)),
      ("user", jBytes username),
      ("a_secret", jStr (hexOfNat a))],
    jObj [("accepted", jBool accepted),
      ("A", jStr (hexOfNat bigA)), ("K", jBytes sess.k),
      ("Khex", jStr (hexOfNat (fromBytesLe sess.k))),
      ("M1", jStr (hexOfBytes m1)),
      ("M2", jStr (hexOfBytes (serverProofM2 sha1Real sess))),
      ("match", jBool (!flip))],
    pins)

def proofPayloads : List (String × String × String × List String) :=
  proofCases.map fun (u, a, flip, pins) => proofPayload u a flip pins

/-! ## `reconnect_verify`: P-SRP-18 digests, padding + zero arms -/

/-- The canonical proof-session `K` as the reconnect key value. -/
def keyTest : Nat :=
  fromBytesLe (runProof (bytesOfAscii "TESTUSER")
    (natOfHexInput testAHex)).2.1.k

/-- A fixed 16-byte reconnect value (the VALUE; randomness itself is
an oracle input and its forcing math has no callable Rust unit, so
`reconnectChallenge` carries no vectors — see the module doc). -/
def proofTest : Nat := natOfHexInput "FEDCBA9876543210FEDCBA9876543210"

/-- The expected reconnect digest for the given inputs. -/
def rcDigest (login r1 : List Nat) (proof key : Nat) : List Nat :=
  sha1Of sha1Real
    [login, feed (fromBytesLe r1), feed proof, feed key]

/-- Flip the low byte (wrong-proof shape). -/
def flipByte0 : List Nat → List Nat
  | [] => []
  | b :: bs => (Nat.xor b 0xFF) :: bs

def r1Test : List Nat :=
  (List.range 16).map fun i => i + 1

def reconnectCases : List (List Nat × List Nat × Nat × Nat × List Nat
    × Bool × List String) :=
  [(bytesOfAscii "TESTUSER", r1Test, proofTest, keyTest,
    rcDigest (bytesOfAscii "TESTUSER") r1Test proofTest keyTest,
    true, ["rc-honest"]),
    (bytesOfAscii "TESTUSER", r1Test, proofTest, keyTest,
    flipByte0
      (rcDigest (bytesOfAscii "TESTUSER") r1Test proofTest keyTest),
    false, ["rc-r2flip"]),
    (bytesOfAscii "TESTUSER", [2, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
      13, 14, 15, 16], proofTest, keyTest,
    rcDigest (bytesOfAscii "TESTUSER") r1Test proofTest keyTest,
    false, ["rc-r1flip"]),
    (List.replicate 52 76, [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0], 7, 9,
    rcDigest (List.replicate 52 76) [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0, 0, 0] 7 9,
    true, ["rc-pad55"]),
    (List.replicate 53 76, [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0], 7, 9,
    rcDigest (List.replicate 53 76) [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0, 0, 0] 7 9,
    true, ["rc-pad56"]),
    (List.replicate 54 76, [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0], 7, 9,
    rcDigest (List.replicate 54 76) [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0, 0, 0] 7 9,
    true, ["rc-pad57"]),
    (bytesOfAscii "TESTUSER", [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0], proofTest, keyTest,
    rcDigest (bytesOfAscii "TESTUSER") [7, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      0, 0, 0, 0, 0, 0] proofTest keyTest,
    true, ["rc-trail0-r1"]),
    ([], r1Test, proofTest, keyTest,
    rcDigest [] r1Test proofTest keyTest,
    true, ["rc-empty-login", "guard-inline-nodiff"]),
    (bytesOfAscii "TESTUSER", r1Test, 0, keyTest,
    rcDigest (bytesOfAscii "TESTUSER") r1Test 0 keyTest,
    true, ["rc-zero-proof", "guard-inline-nodiff"]),
    (bytesOfAscii "TESTUSER", r1Test, proofTest, 0,
    rcDigest (bytesOfAscii "TESTUSER") r1Test proofTest 0,
    true, ["rc-zero-key", "guard-inline-nodiff"]),
    (bytesOfAscii "TESTUSER", List.replicate 16 0, proofTest, keyTest,
    rcDigest (bytesOfAscii "TESTUSER") (List.replicate 16 0) proofTest
      keyTest,
    true, ["rc-r1zero"])]

def reconnectPayload (login r1 : List Nat) (proof key : Nat)
    (r2 : List Nat) (ok : Bool) (pins : List String)
    : (String × String × String × List String) :=
  ("reconnect_verify",
    jObj [("login", jBytes login), ("r1", jBytes r1),
      ("proof", jStr (hexOfNat proof)),
      ("key", jStr (hexOfNat key)),
      ("r2", jBytes r2)],
    jObj [("digest",
        jStr (hexOfBytes (rcDigest login r1 proof key))),
      ("match", jBool ok)],
    pins)

def reconnectPayloads : List (String × String × String × List String) :=
  reconnectCases.map fun (login, r1, proof, key, r2, m, pins) =>
    reconnectPayload login r1 proof key r2 m pins

/-! ## `challenge_pkt`: P-SRP-19 layouts, builds × PIN × salt shape -/

def pinTest : List Nat × List Nat :=
  ([0x12, 0x34, 0x56, 0x78], (List.range 16).map fun i => i + 0xA0)

def challengeCases : List (Nat × Option (List Nat × List Nat) × List Nat
    × List String) :=
  [(5875, none, saltWireBytes sessTest, ["pkt-5875"]),
    (5427, none, saltWireBytes sessTest, ["pkt-5427-notail"]),
    (5428, none, saltWireBytes sessTest, ["pkt-5428-tail0"]),
    (6005, none, saltWireBytes sessTest, ["pkt-6005"]),
    (8089, none, saltWireBytes sessTest, ["pkt-8089"]),
    (5875, some pinTest, saltWireBytes sessTest, ["pkt-5875-pin"]),
    (5428, some pinTest, saltWireBytes sessTest, ["pkt-5428-pin"]),
    (5875, none, [1], ["pkt-shortsalt"]),
    (5875, none,
      toBytesLe (natOfHexInput credRustTest.saltHex), ["pkt-salt31"])]

def challengePayload (build : Nat) (pin : Option (List Nat × List Nat))
    (salt : List Nat) (pins : List String)
    : (String × String × String × List String) :=
  let pinJ :=
    match pin with
    | some (seed, psalt) =>
      jObj [("present", jBool true), ("seed", jBytes seed),
        ("salt16", jBytes psalt)]
    | none => jObj [("present", jBool false)]
  ("challenge_pkt",
    jObj [("B32", jBytes (publicBBytes32 sessTest)),
      ("g", jBytes (toBytesLe generatorG)),
      ("N32", jBytes (toBytesLePadded primeN 32)),
      ("salt", jBytes salt), ("build", toString build),
      ("pin", pinJ)],
    jObj [("pkt", jBytes (logonChallengeSuccess
      (publicBBytes32 sessTest) (toBytesLe generatorG)
      (toBytesLePadded primeN 32) salt build pin))],
    pins)

def challengePayloads : List (String × String × String × List String) :=
  challengeCases.map fun (build, pin, salt, pins) =>
    challengePayload build pin salt pins

/-! ## `proof_success_pkt`: P-SRP-20 build arms -/

/-- The canonical `M2` bytes. -/
def m2Test : List Nat :=
  serverProofM2 sha1Real
    (runProof (bytesOfAscii "TESTUSER") (natOfHexInput testAHex)).2.1

def proofSuccessPayloads : List (String × String × String × List String) :=
  ([0, 5875, 6298, 6299, 8088, 8089, 65535].map fun build =>
    ("proof_success_pkt",
      jObj [("build", toString build), ("m2", jBytes m2Test)],
      jObj [("pkt", jBytes (logonProofSuccess build m2Test))],
      ["proofpkt-" ++ toString build]))

/-! ## `failure_pkts`: challenge + proof-stage failure shapes -/

def failurePayloads : List (String × String × String × List String) :=
  ([0x04, 0x09, 0x0D].map fun err =>
    ("failure_pkts",
      jObj [("stage", jStr "challenge"),
        ("error", toString err)],
      jObj [("pkt", jBytes (challengeFailure err))],
      ["fail-challenge-" ++ toString err]))
  ++ ([(cmdLogonProof, wowFailUnknownAccount, "proof-unknown"),
      (cmdLogonProof, wowFailVersionInvalid, "proof-version"),
      (cmdReconnectProof, wowSuccess, "reconnect-success")].map
      fun (cmd, err, tag) =>
    ("failure_pkts",
      jObj [("stage", jStr "logon"), ("cmd", toString cmd),
        ("error", toString err)],
      jObj [("pkt", jBytes (logonFailure cmd err))],
      ["fail-" ++ tag]))

/-! ## `ra_auth` / `soap_auth`: EXC-SRP-5 call sites, value-diffed -/

/-- One RA/SOAP row: raw credential bytes plus raw database hex
(canonical or otherwise). Security arms stay fixed in the Rust test
(RA: security 1, min level 0, unrestricted; SOAP: security 6), so
every verdict here is exactly the password half
`passwordMatchesVerifier`. -/
structure SiteRow where
  user : List Nat
  pass : List Nat
  userUpper : List Nat
  passUpper : List Nat
  saltHex : String
  storedHex : String
  tag : String
  exc : List String

def shaNibblesTest : List Nat :=
  shaPassHash sha1Real credTestUser.userUpper credTestUser.passUpper

def vSaltZeroHex : String :=
  hexOfNat (calculateVerifier sha1Real (some shaNibblesTest) 0)

def vSaltOneHex : String :=
  hexOfNat (calculateVerifier sha1Real (some shaNibblesTest) 1)

def siteRows : List SiteRow :=
  [⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    credTestUser.saltHex, hexOfNat vTest, "canonical", []⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    credTestUser.saltHex, "00" ++ hexOfNat vTest, "padded",
    ["exc-srp-5"]⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    credTestUser.saltHex, (hexOfNat vTest).toLower, "lower",
    ["exc-srp-5"]⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    "ZZ", vSaltZeroHex, "garbagesalt",
    ["exc-srp-2", "exc-srp-5"]⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    "ZZ", "QQ", "garbageboth", ["exc-srp-2", "exc-srp-5"]⟩,
    ⟨credTestUser.user, bytesOfAscii "password123X",
    credTestUser.userUpper, bytesOfAscii "PASSWORD123X",
    credTestUser.saltHex, hexOfNat vTest, "wrongpw", []⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    "1", vSaltOneHex, "shortsalt", []⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    "0", vSaltZeroHex, "zerosalt", ["exc-srp-2"]⟩,
    ⟨credTestUser.user, credTestUser.pass,
    credTestUser.userUpper, credTestUser.passUpper,
    credTestUser.saltHex, "", "emptystored", ["exc-srp-5"]⟩]

def sitePayload (fn decisionDeny : String) (c : SiteRow)
    : (String × String × String × List String) :=
  let pw :=
    passwordMatchesVerifier sha1Real c.userUpper c.passUpper
      (hexStringToNibbles c.saltHex)
      (hexStringToNibbles c.storedHex)
  (fn,
    jObj [("user", jBytes c.user), ("pass", jBytes c.pass),
      ("salt_hex", jStr c.saltHex),
      ("stored_hex", jStr c.storedHex)],
    jObj [("pw_match", jBool pw),
      ("decision", jStr (if pw then "accept" else decisionDeny))],
    ["site-" ++ c.tag] ++ c.exc)

def raPayloads : List (String × String × String × List String) :=
  siteRows.map (sitePayload "ra_auth" "reject")

def soapRows : List SiteRow :=
  siteRows.filter fun c =>
    c.tag == "canonical" || c.tag == "padded" || c.tag == "wrongpw"
      || c.tag == "garbagesalt" || c.tag == "shortsalt"

def soapPayloads : List (String × String × String × List String) :=
  soapRows.map (sitePayload "soap_auth" "deny401")

/-! ## Assembly -/

def allPayloads : List (String × String × String × List String) :=
  sha1ProbePayloads ++ constsPayloads ++ encodePayloads ++ padPayloads
    ++ decodePayloads ++ hexPayloads ++ shaPassPayloads
    ++ verifierPayloads ++ ephemeralPayloads ++ sessionPayloads
    ++ proofPayloads ++ reconnectPayloads ++ challengePayloads
    ++ proofSuccessPayloads ++ failurePayloads ++ raPayloads
    ++ soapPayloads

def withIds : Nat → List (String × String × String × List String)
    → List String
  | _, [] => []
  | n, (fn, inj, outj, pins) :: rest =>
    jObj [("id", toString n), ("fn", jStr fn), ("in", inj),
      ("lean", outj), ("pins", jPins pins)] :: withIds (n + 1) rest

/-- The golden JSONL lines, IDs assigned sequentially from 0. -/
def srpGoldenLines : List String := withIds 0 allPayloads

end AzerothSpec.SrpGen

