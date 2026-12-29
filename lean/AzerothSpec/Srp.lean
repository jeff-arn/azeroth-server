/-
SRP6 logon handshake — Lean 4 model (SRP seam JEF-327, slice JEF-364).

Pins: each definition is pinned in its doc comment to the Rust
source and to the C++ parity oracle (VMaNGOS is Tier 1 truth; see
`agent-docs/spec-mapping.md`, reqs P-SRP-1..P-SRP-23). This file models
the RUST behavior branch-for-branch. Where Rust and C++ diverge,
the divergence stays a named exception (EXC-SRP-1..EXC-SRP-6)
recorded at the exact definition it touches; nothing is smoothed
toward either side. Theorems over this model and the vector
comparison against Rust are the following slices.

One-model verdict (inventory JEF-363): a single linear pipeline
over one `Nat`/bytes substrate with SHA-1 as an oracle input, in
six sections — Encode, Verifier, Ephemeral, SessionKey, Proofs,
Reconnect. No submodels.

Rust sources:
* SRP math: `vmangos-rs/crates/mangos-protocol/src/srp.rs`
* Packet builders: `vmangos-rs/crates/mangos-protocol/src/auth.rs`
  (:7-39 command/result bytes, :189-252 builders)
* Auth flow: `vmangos-rs/crates/mangos-auth/src/main.rs`
  (:932-942 random helper, :1106-1125 reconnect challenge,
  :1205-1214 broken-row gate, :1246-1284 ephemeral + challenge,
  :1345-1458 logon proof, :1461-1505 wrong password,
  :1557-1608 reconnect proof)
* RA/SOAP password checks:
  `vmangos-rs/crates/mangosd/src/remote_admin.rs:95-110`,
  `vmangos-rs/crates/mangosd/src/soap.rs:112-119`

C++ oracle: `shared/Crypto/Authentication/SRP6.cpp` (+ `SRP6.h`),
`shared/Crypto/BigNumber.cpp`, `shared/Crypto/Hash/SHA1.cpp`,
`realmd/AuthSocket.cpp`, `realmd/AuthCodes.h`,
`game/AccountMgr.cpp`, `shared/Util.h`, `shared/Util.cpp`.
All under `vmangos/src/`.

Substrate, uniform across the file:

* A `BigUint`/`BigNumber` value is an unbounded `Nat`. This is
  exact, not an idealization: both implementations are arbitrary
  precision. Modular exponentiation is `modPow` below
  (square-and-multiply), so every definition stays computable
  for the vector slice.
* Bytes are `List Nat`. Encoders produce values below `256` by
  construction; decoders mask each input byte with `% 256`, so a
  model byte list means exactly what the Rust `u8` slice with
  those low bytes means, for every input. Byte order is explicit
  at every definition: integers feed and travel little-endian
  (minimal or padded), hex travels as big-endian text, digests
  feed raw. The two big-endian exceptions in the wider auth
  flow (PIN grid seed, TOTP step) are outside this seam.
* SHA-1 is an oracle input: definitions that hash take an
  explicit `sha1 : List Nat → List Nat` argument. The oracle
  contract is a 20-byte digest; the model stays total for any
  oracle output, and no property of SHA-1 itself is used.
* Uppercasing is an oracle input: `shaPassHash` takes the
  already-uppercased username/password bytes. The Rust/C++
  uppercase divergence is EXC-SRP-1, named there.
* Randomness is an oracle input: salt, server ephemeral `b`,
  and the reconnect value take their random byte strings as
  arguments. The pure forcing Rust applies to those bytes
  (top bit set, odd) is modeled (`forcedRandomValue`); its
  divergence class against C++ `BN_rand` is EXC-SRP-6.
* Hex strings are nibble lists (`List Nat`, values below `16`,
  masked at decode) in text order. Letter case lives at the
  string boundary and stays out (U-SRP-2: `BN_hex2bn`
  garbage/empty and `BN_bn2hex` padding semantics are
  unresolved; canonical database rows are unaffected). A failed
  hex parse enters as `none : Option (List Nat)`, mirroring
  Rust `bn_from_hex` returning `Option`.

Explicitly OUT of this seam: SHA-1 internals, uppercase, live
RNG, PIN/TOTP verification bodies (the PIN result enters
`logonProofStep` as a `Bool`; the challenge PIN tail enters as
prebuilt data), the `VerifyVersion` body (P-SRP-22 is adjacent;
its result enters as a `Bool`), world-side consumption of `K`,
socket close-vs-hang mechanics (the arms are returned as data;
EXC-SRP-3/EXC-SRP-4 name the observable difference), and the
dashboard padded-salt defect (a dashboard-side bug outside both
servers; Rust matches C++ on the minimal salt feed, P-SRP-7).
Unresolved items U-SRP-1..U-SRP-3 from the inventory stay
unresolved here and are named at the definitions they touch.
-/

namespace AzerothSpec.Srp

/-! ## Encode -/

/-- P-SRP-5: the SRP prime `N` (Rust `N_HEX`, srp.rs:13; C++
`SRP6` constructor `SRP6.cpp:31`). Both sides parse the same
64-digit hex constant; the literal below is that value. -/
def primeN : Nat :=
  0x894B645E89E1535BBDAD5B8B290650530801B18EBFBF5E8FAB3C82872A3E9BB7

/-- P-SRP-5: the SRP generator `g = 7` (Rust srp.rs:15; C++
SRP6.cpp:32). -/
def generatorG : Nat := 7

/-- Salt size in bytes (Rust `SALT_BYTES`, srp.rs:17; C++
`s_BYTE_SIZE`, SRP6.h:30). -/
def saltBytes : Nat := 32

/-- The static version-challenge bytes shipped in the logon and
reconnect challenge responses (Rust `VERSION_CHALLENGE`,
auth.rs:37-39; C++ `VersionChallenge`, AuthSocket.cpp:61). -/
def versionChallenge : List Nat :=
  [0xBA, 0xA3, 0x1E, 0x99, 0xA0, 0x0B, 0x21, 0x57,
   0xFC, 0x37, 0x3F, 0xB3, 0x69, 0xCD, 0xD2, 0xF1]

/-- Logon command byte `AUTH_LOGON_CHALLENGE` (Rust auth.rs:8). -/
def cmdLogonChallenge : Nat := 0x00

/-- Logon command byte `AUTH_LOGON_PROOF` (Rust auth.rs:9). -/
def cmdLogonProof : Nat := 0x01

/-- Logon command byte `AUTH_RECONNECT_CHALLENGE` (Rust
auth.rs:10). -/
def cmdReconnectChallenge : Nat := 0x02

/-- Logon command byte `AUTH_RECONNECT_PROOF` (Rust auth.rs:11). -/
def cmdReconnectProof : Nat := 0x03

/-- Result byte `WOW_SUCCESS` (Rust auth.rs:23; C++
AuthCodes.h:61). -/
def wowSuccess : Nat := 0x00

/-- Result byte `WOW_FAIL_UNKNOWN_ACCOUNT`, also the
wrong-password reply code on both sides (Rust auth.rs:25; C++
AuthCodes.h:65). -/
def wowFailUnknownAccount : Nat := 0x04

/-- Result byte `WOW_FAIL_VERSION_INVALID` (Rust auth.rs:27; C++
AuthCodes.h:71). -/
def wowFailVersionInvalid : Nat := 0x09

/-- Result byte `WOW_FAIL_FAIL_NOACCESS`, the broken-row reply
(P-SRP-23; Rust auth.rs:29; C++ AuthCodes.h:75). -/
def wowFailFailNoaccess : Nat := 0x0D

/-- Account flag `PROPASS` sent on builds from 8089 (Rust
auth.rs:256; C++ AuthSocket.cpp:187). -/
def accountFlagPropass : Nat := 0x0040_0000

/-- Fuel loop for `toBytesLe`: emits low bytes first, stopping at
zero. The fuel is the value itself plus one at the single call
site, which always covers the byte count, so the truncation arm
is unreachable there and keeps the definition structural. -/
def toBytesLeGo : Nat → Nat → List Nat
  | 0, _ => []
  | _ + 1, 0 => []
  | fuel + 1, n => (n % 256) :: toBytesLeGo fuel (n / 256)

/-- P-SRP-1: minimal little-endian encoding, empty for zero
(Rust `bn_as_byte_array`, srp.rs:31-33 over `to_bytes_le`; C++
`BigNumber::AsByteArray()` with default minimum size and
`reverse`, BigNumber.cpp:138-158 — zero has zero bytes on both
sides). This is the one feed encoding for the whole pipeline. -/
def toBytesLe (n : Nat) : List Nat :=
  toBytesLeGo (n + 1) n

/-- P-SRP-2: little-endian encoding zero-extended at the high
end to at least `minSize` bytes; longer values keep their full
minimal encoding (Rust `bn_as_byte_array_padded`, srp.rs:38-44;
C++ `AsByteArray(minSize)`, BigNumber.cpp:138-158, where the
leading big-endian pad becomes trailing zeros after the
reverse — the same bytes). -/
def toBytesLePadded (n minSize : Nat) : List Nat :=
  let bytes := toBytesLe n
  bytes ++ List.replicate (minSize - bytes.length) 0

/-- P-SRP-3: little-endian bytes to integer (Rust
`bn_from_binary`, srp.rs:48-50; C++ `SetBinary`,
BigNumber.cpp:45-51, which reverses then reads big-endian — the
same value). Each byte is masked to its low eight bits, the
`u8` reading. Trailing zero bytes contribute nothing, which is
what makes minimal-feed round trips value-preserving. -/
def fromBytesLe (bs : List Nat) : Nat :=
  bs.foldr (fun b acc => (b % 256) + 256 * acc) 0

/-- Big-endian bytes to integer, the decode Rust applies to its
random byte buffers (srp.rs:102 and :148, main.rs:941, all
`from_bytes_be`). C++ generates those values inside OpenSSL
(`BN_rand`, BigNumber.cpp:55) with no byte buffer to pin; see
EXC-SRP-6 at `forcedRandomValue`. -/
def fromBytesBe (bs : List Nat) : Nat :=
  bs.foldl (fun acc b => acc * 256 + (b % 256)) 0

/-- P-SRP-1: the SHA-1 feed of an integer is its minimal
little-endian encoding (Rust `feed`, srp.rs:73-75; C++
`SHA1::Generator::UpdateData(BigNumber)`, SHA1.cpp:47-51).
Zero feeds zero bytes on both sides — the fact the verifier's
leading feed depends on (P-SRP-7). -/
def feed (n : Nat) : List Nat :=
  toBytesLe n

/-- SHA-1 over the concatenation of ordered parts, with SHA-1
itself as the oracle argument (Rust `sha1_of`, srp.rs:65-71;
C++ `SHA1::Generator` update sequence, SHA1.cpp:35-60). Part
order is the pin at every call site. -/
def sha1Of (sha1 : List Nat → List Nat) (parts : List (List Nat)) :
    List Nat :=
  sha1 (parts.foldr List.append [])

/-- Fuel loop for `toHexNibbles`: most significant nibble first. -/
def toHexGo : Nat → Nat → List Nat
  | 0, _ => []
  | _ + 1, 0 => []
  | fuel + 1, n => toHexGo fuel (n / 16) ++ [n % 16]

/-- P-SRP-4 (encode half): unpadded big-endian hex as a nibble
list; zero is the single nibble `0` (Rust `bn_to_hex`,
srp.rs:54-56 — `to_str_radix(16)` uppercased, `"0"` for zero;
C++ `AsHexStr`/`BN_bn2hex`, BigNumber.cpp:160-166). Letter case
is a string-boundary property and stays out. U-SRP-2: whether
`BN_bn2hex` ever pads a leading zero nibble is unresolved;
canonical values here (verifiers, salts, session keys) are
compared as values on the Rust side, so the open point only
reaches the C++ exact-string compare under EXC-SRP-5. -/
def toHexNibbles (n : Nat) : List Nat :=
  if n = 0 then [0] else toHexGo (n + 1) n

/-- P-SRP-4 (decode half): a nibble list to its value, each
nibble masked to its low four bits. The empty list folds to
`0`; empty source text never arrives as `some []` from the
Rust parser (it fails and enters as `none`), and unparseable
text never reaches here at all (see `parseHex`). -/
def fromHexNibbles (ns : List Nat) : Nat :=
  ns.foldl (fun acc d => acc * 16 + (d % 16)) 0

/-- Hex parse with failure (Rust `bn_from_hex`, srp.rs:61-63,
either letter case; C++ `SetHexStr`/`BN_hex2bn`,
BigNumber.cpp:53). The input is `none` exactly when the source
text fails to parse; in the nibble substrate a present list
always has the value `fromHexNibbles` gives. U-SRP-2: the exact
`BN_hex2bn` verdict on garbage and empty text is unresolved, so
this seam pins canonical rows and names the gap (EXC-SRP-5
scope). -/
def parseHex (hex : Option (List Nat)) : Option Nat :=
  hex.map fromHexNibbles

/-- Parse-or-zero: a failed parse and an all-zero string both
become `0` (Rust `bn_from_hex(..).unwrap_or_default()` —
srp.rs:112, remote_admin.rs:105 and :107, soap.rs:112 and
:114). There is no C++ counterpart at those call sites: the C++
verifier and setters reject instead (EXC-SRP-2, EXC-SRP-5). -/
def hexOrZero (hex : Option (List Nat)) : Nat :=
  (parseHex hex).getD 0

/-- The usable-database-value gate shared by both sides:
parses, and is nonzero (Rust challenge filter,
main.rs:1205-1206; C++ `SetVerifier`/`SetSalt` success
condition, SRP6.cpp:177-188 — parse count nonzero and value
nonzero). Drives P-SRP-23 through `dbGate`. -/
def parseNonzeroHex (hex : Option (List Nat)) : Option Nat :=
  (parseHex hex).filter (fun v => v != 0)

/-- Fixed-width hex of raw bytes, two nibbles per byte, high
nibble first (Rust `sha_pass_hash` output formatting `{b:02X}`,
srp.rs:86-91; C++ `hexEncodeByteArray`, Util.cpp:512-529).
Unlike `toHexNibbles` this keeps leading zeros: a 20-byte digest
is always 40 nibbles. -/
def bytesToHexNibbles (bs : List Nat) : List Nat :=
  bs.flatMap (fun b => [(b % 256) / 16, b % 16])

/-- Fuel loop for `modPow`: square-and-multiply from the low
exponent bit up, reducing at every step. -/
def modPowGo (modulus : Nat) : Nat → Nat → Nat → Nat → Nat
  | 0, _, _, acc => acc % modulus
  | fuel + 1, b, e, acc =>
    if e = 0 then acc % modulus
    else
      let acc' := if e % 2 = 1 then (acc * b) % modulus else acc
      modPowGo modulus fuel ((b * b) % modulus) (e / 2) acc'

/-- Modular exponentiation (Rust `BigUint::modpow`, used at
srp.rs:123, :156, :192; C++ `BigNumber::ModExp`/`BN_mod_exp`,
BigNumber.cpp:120-130). Modulus zero never occurs in this seam
(the only modulus is `primeN`); the definition returns `0`
there to stay total, where both libraries would fail. -/
def modPow (base exp modulus : Nat) : Nat :=
  if modulus = 0 then 0 else modPowGo modulus (exp + 1) base exp 1

/-- Byte at a position, `0` past the end. The session-key
interleave reads fixed positions of padded buffers and of
oracle digests (srp.rs:254-263); on canonical inputs every
position exists, and the `0` arm keeps short oracle outputs
total instead of partial. -/
def getByte (bs : List Nat) (i : Nat) : Nat :=
  (bs.drop i).headD 0

/-- Bytewise xor of two byte lists, stopping at the shorter
(the proof constant loop, srp.rs:202-204; C++ SRP6.cpp:50-53).
Both loops run over 20-byte digests; inputs are masked to bytes
first, as `u8` xor would. -/
def xorBytes (xs ys : List Nat) : List Nat :=
  List.zipWith (fun x y => Nat.xor (x % 256) (y % 256)) xs ys

/-- Force a bit mask into the first byte of a buffer (Rust
`bytes[0] |= 0x80` at srp.rs:100 and :146, main.rs:936). The
empty buffer has no first byte; Rust buffers are fixed-size and
never empty at those sites. -/
def forceFirstByte (mask : Nat) : List Nat → List Nat
  | [] => []
  | b :: bs => (b % 256 ||| mask) :: bs

/-- Force a bit mask into the last byte of a buffer (Rust
`bytes[len - 1] |= 0x01` at srp.rs:101 and :147, main.rs:939). -/
def forceLastByte (mask : Nat) (bs : List Nat) : List Nat :=
  (forceFirstByte mask bs.reverse).reverse

/-- EXC-SRP-6 (substrate): a random value from forced random
bytes — first (most significant) byte gains `0x80`, last byte
gains `0x01`, then a big-endian decode, so the value always has
the buffer's full bit length and is odd. Rust applies this at
every in-scope random site (`generate_salt` srp.rs:100-102,
host `b` srp.rs:146-148, `random_biguint` main.rs:935-941).
C++ instead calls `BN_rand(bn, numbits, 0, 1)` (BigNumber.cpp:55;
SRP6.cpp:37 and :92-93; AuthSocket.cpp:430 and :874).
U-SRP-1: the most-significant-bit semantics of that `top = 0`
call against the deployed OpenSSL version are unresolved, so
whether the C++ distribution forces the top bit like Rust is
open; production evidence favors agreement (real C++ salts are
32 bytes). The divergence stays named here and at each wrapper;
the random bytes themselves are oracle inputs. -/
def forcedRandomValue (randBytes : List Nat) : Nat :=
  fromBytesBe (forceLastByte 0x01 (forceFirstByte 0x80 randBytes))

/-! ## Verifier -/

/-- P-SRP-9: a fresh salt from 32 random bytes (Rust
`generate_salt`, srp.rs:97-103; C++ `SetRand(256)` inside
`CalculateVerifier`, SRP6.cpp:92-93, reached in production from
account creation at AccountMgr.cpp:56-59). The forcing class is
EXC-SRP-6 (see `forcedRandomValue`). Rust callers today are
tests; the arm is latent but modeled as written. The input is
the random byte string itself, 32 bytes at the real call site. -/
def generateSalt (rand32 : List Nat) : Nat :=
  forcedRandomValue rand32

/-- P-SRP-6: the identity hash of the uppercased
`username:password` string, rendered as 40 hex nibbles (Rust
`sha_pass_hash`, srp.rs:80-92; C++ `CalculateShaPassHash`,
AccountMgr.cpp:296-304, over `name + ":" + password` with
`hexEncodeByteArray` output). Arguments arrive already
uppercased — uppercasing is an oracle input, not modeled. The
separator byte is the colon, 58.

EXC-SRP-1 (named here, at the only consumer of uppercasing):
Rust uppercases with full Unicode `to_uppercase`
(srp.rs:83-84); C++ passes both strings through
`normalizeString` (AccountMgr.cpp:282-294), whose
`wcharToUpperOnlyLatin` lifts only basic Latin `a-z`
(Util.h:182-189, :351) and which also rejects invalid UTF-8 and
overlong names. On non-ASCII input the two hash different
strings (for example ß or é), so the same account can verify
under one server and not the other. The model takes the
uppercased bytes as given and resolves nothing. -/
def shaPassHash (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat) : List Nat :=
  bytesToHexNibbles (sha1 (userUpper ++ [58] ++ passUpper))

/-- P-SRP-7 (digest placement): the 20-byte `mDigest` buffer —
the identity value's minimal little-endian bytes copied to the
front of a zeroed 20-byte buffer, then the whole buffer
reversed (Rust srp.rs:113-118; C++ SRP6.cpp:106-111). An
identity longer than 20 bytes copies nothing and leaves the
zero buffer (both sides guard the copy the same way); canonical
identity hashes are 20 bytes at most, where the result is the
big-endian 20-byte form — leading zero digest bytes are
restored, which is the point of the construction. -/
def mDigestOf (identity : Nat) : List Nat :=
  let iBytes := toBytesLe identity
  let buf :=
    if iBytes.length ≤ 20 then
      iBytes ++ List.replicate (20 - iBytes.length) 0
    else
      List.replicate 20 0
  buf.reverse

/-- P-SRP-7 (exponent): `x = SHA1(feed 0 || feed s || mDigest)`
read as a little-endian integer. The leading feed is C++'s
`UpdateData(A)` with `A` still default-zero (SRP6.cpp:114),
which Rust writes as an explicit empty slice (srp.rs:119-121);
`feed 0` is empty, so the part is kept for shape and contributes
no bytes. The salt feed is minimal, not padded to 32: on a short
salt the two differ, and Rust follows C++ (the padded variant
is a dashboard-side defect outside this seam; full-length salts
make the feeds coincide). -/
def verifierX (sha1 : List Nat → List Nat) (salt identity : Nat) :
    Nat :=
  fromBytesLe
    (sha1Of sha1 [feed 0, feed salt, mDigestOf identity])

/-- P-SRP-7: the password verifier `v = g^x mod N` (Rust
`calculate_verifier`, srp.rs:111-124; C++
`SRP6::CalculateVerifier`, SRP6.cpp:97-125). The identity hex
parses through `hexOrZero`, exactly as Rust
`unwrap_or_default`s it (srp.rs:112).

EXC-SRP-2 (named here): on a zero or unparseable salt, C++
refuses — `CalculateVerifier` returns false and computes no
verifier (SRP6.cpp:99-100; the same gate in `SetSalt`,
SRP6.cpp:179-180). Rust has no such gate: this definition
computes through with whatever salt value it is given,
including `0` from a garbage database salt at the RA/SOAP call
sites. The logon path never reaches here with a broken row —
`dbGate` stops it first (P-SRP-23) — so the divergence is
observable only through `passwordMatchesVerifier`. -/
def calculateVerifier (sha1 : List Nat → List Nat)
    (shaPassHex : Option (List Nat)) (salt : Nat) : Nat :=
  modPow generatorG (verifierX sha1 salt (hexOrZero shaPassHex)) primeN

/-- The RA/SOAP password check: recompute the verifier from the
presented password and compare integers (Rust
remote_admin.rs:105-110 and soap.rs:112-119 — salt and stored
verifier both parse-or-zero, then `expected == stored`). The
security-level arms of those handlers are outside this seam;
this is the password half only.

EXC-SRP-5 (named here): C++ checks differently —
`CalculateVerifier` must succeed (the EXC-SRP-2 gate) and then
`ProofVerifier` compares the stored text exactly against
`v.AsHexStr()` (AccountMgr.cpp:271-273, SRP6.cpp:166). The two
agree on canonical database rows (unpadded uppercase hex, the
form both account-creation paths write). They diverge on
non-canonical rows: padded or lowercase stored verifier text
passes the Rust integer compare and fails the C++ string
compare, and a garbage salt computes through as `0` in Rust
while C++ rejects outright. Modeled as Rust behaves. -/
def passwordMatchesVerifier (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat)
    (saltHex storedVHex : Option (List Nat)) : Bool :=
  let expected :=
    calculateVerifier sha1
      (some (shaPassHash sha1 userUpper passUpper))
      (hexOrZero saltHex)
  expected == hexOrZero storedVHex

/-! ## Ephemeral -/

/-- Server-side session state for one logon (Rust `SrpSession`,
srp.rs:128-136; C++ `SRP6` fields `b, B, v, s, A, K, M`,
SRP6.h:111-116 — `N` and `g` are the constants above, and `u`
and `S` are locals of the session-key step on both sides).
`k` is the 40-byte interleaved strong key and `m` the 20-byte
expected client proof, both zero-filled until their steps run,
as in Rust. -/
structure Session where
  /-- Server private ephemeral `b`. -/
  b : Nat
  /-- Server public ephemeral `B`. -/
  publicB : Nat
  /-- Password verifier `v`. -/
  v : Nat
  /-- Account salt `s`. -/
  s : Nat
  /-- Client public ephemeral `A`, zero until presented. -/
  a : Nat
  /-- Strong session key `K` in interleaved byte form. -/
  k : List Nat
  /-- Expected client proof `M` as digest bytes. -/
  m : List Nat
deriving DecidableEq

/-- P-SRP-8: the host public ephemeral
`B = (3v + g^b) mod N` (Rust srp.rs:156-157; C++
SRP6.cpp:38-39). -/
def hostPublicB (v b : Nat) : Nat :=
  (v * 3 + modPow generatorG b primeN) % primeN

/-- Session setup with an injected private ephemeral (Rust
`host_ephemeral_with_b`, srp.rs:154-167). `A` starts at zero
and `K`/`M` start zero-filled, exactly as constructed there. -/
def hostEphemeralWithB (v s b : Nat) : Session :=
  { b := b, publicB := hostPublicB v b, v := v, s := s, a := 0,
    k := List.replicate 40 0, m := List.replicate 20 0 }

/-- Session setup with a fresh private ephemeral from 19 random
bytes (Rust `host_ephemeral`, srp.rs:142-149 — 152 forced bits;
C++ `b.SetRand(19 * 8)`, SRP6.cpp:37). The forcing class is
EXC-SRP-6 (see `forcedRandomValue`); the random bytes are the
oracle input. -/
def hostEphemeral (v s : Nat) (rand19 : List Nat) : Session :=
  hostEphemeralWithB v s (forcedRandomValue rand19)

/-- `B` on the wire: 32-byte little-endian, zero-padded (Rust
`public_b_bytes32`, srp.rs:171-173; C++ `AsByteArray(32)`,
AuthSocket.cpp:408). P-SRP-2 shape; contrast `saltWireBytes`. -/
def publicBBytes32 (sess : Session) : List Nat :=
  toBytesLePadded sess.publicB 32

/-- The salt on the wire: minimal little-endian, never padded
(Rust `salt_bytes`, srp.rs:177-179; C++ `s.AsByteArray()` with
no minimum, AuthSocket.cpp:413 — the "32 bytes" comment there
holds only because generated salts are full-length). -/
def saltWireBytes (sess : Session) : List Nat :=
  toBytesLe sess.s

/-- P-SRP-23: the broken-row gate at challenge time. Both
database values must parse nonzero (`parseNonzeroHex`), else
there is no session and the handler replies
`challengeFailure wowFailFailNoaccess` (Rust main.rs:1205-1214;
C++ `SetVerifier`/`SetSalt` failure arm, AuthSocket.cpp:367-372).
Recovered here, so EXC-SRP-2 never bites on the logon path. -/
def dbGate (vHex sHex : Option (List Nat)) : Option (Nat × Nat) :=
  match parseNonzeroHex vHex, parseNonzeroHex sHex with
  | some v, some s => some (v, s)
  | _, _ => none

/-- P-SRP-19: the successful logon challenge response layout —
command, a literal zero byte, `WOW_SUCCESS`, `B` (32, padded),
generator length 1, the generator bytes, prime length 32, `N`
(32, padded), the salt (minimal), the 16 version-challenge
bytes, then the PIN tail or, for builds from 5428 without PIN,
a single zero byte; older builds without PIN get no tail byte
(Rust `build_logon_challenge_success`, auth.rs:189-216; C++
AuthSocket.cpp:405-440). The PIN tail data (flag already
chosen by the caller, big-endian-swapped grid seed as its four
wire bytes, 16-byte PIN salt) enters prebuilt: `pin` carries
`(gridSeedBytes, pinSalt)` and the builder writes the flag byte
1 ahead of them (auth.rs:208-211; AuthSocket.cpp:432-434). PIN
internals stay outside this seam. -/
def logonChallengeSuccess (bBytes32 gBytes nBytes32 saltBytes :
    List Nat) (build : Nat)
    (pin : Option (List Nat × List Nat)) : List Nat :=
  let head :=
    [cmdLogonChallenge, 0, wowSuccess] ++ bBytes32 ++ [1] ++
      gBytes ++ [32] ++ nBytes32 ++ saltBytes ++ versionChallenge
  match pin with
  | some (gridSeedBytes, pinSalt) =>
    head ++ [1] ++ gridSeedBytes ++ pinSalt
  | none => if build ≥ 5428 then head ++ [0] else head

/-- A challenge-stage failure: command, zero, error (Rust
`build_challenge_failure`, auth.rs:228-230; the same three-byte
shape the C++ challenge handler assembles, e.g.
AuthSocket.cpp:369). Contrast the two-byte proof-stage
`logonFailure`. -/
def challengeFailure (error : Nat) : List Nat :=
  [cmdLogonChallenge, 0, error % 256]

/-! ## SessionKey -/

/-- P-SRP-10: the degenerate-`A` safeguard — reject `A = 0` and
reject any multiple of `N` (Rust srp.rs:186; C++
SRP6.cpp:74-78). Both tests are kept as written; the first is
subsumed by the second, which the theorem slice can record
without changing the modeled shape. -/
def aAccepted (a : Nat) : Bool :=
  a != 0 && a % primeN != 0

/-- P-SRP-11: the scrambling parameter
`u = SHA1(feed A || feed B)` as a little-endian integer (Rust
srp.rs:189-191; C++ SRP6.cpp:80-83). -/
def scramblerU (sha1 : List Nat → List Nat) (a publicB : Nat) :
    Nat :=
  fromBytesLe (sha1Of sha1 [feed a, feed publicB])

/-- P-SRP-12: the session value
`S = (A * v^u mod N)^b mod N` (Rust srp.rs:192, which reduces
the product explicitly before the outer exponent; C++
SRP6.cpp:85, where modular exponentiation reduces its base
internally — the same value). -/
def sessionValueS (a v u b : Nat) : Nat :=
  modPow ((a * modPow v u primeN) % primeN) b primeN

/-- P-SRP-13: the strong session key `K`. The 32-byte padded
form of `S` splits into its even-position and odd-position
bytes; each 16-byte half is hashed, and the two 20-byte digests
interleave back into 40 bytes (Rust `hash_session_key`,
srp.rs:250-266; C++ `HashSessionKey`, SRP6.cpp:127-154). -/
def hashSessionKey (sha1 : List Nat → List Nat) (sVal : Nat) :
    List Nat :=
  let t := toBytesLePadded sVal 32
  let even := (List.range 16).map (fun i => getByte t (2 * i))
  let odd := (List.range 16).map (fun i => getByte t (2 * i + 1))
  let hashEven := sha1 even
  let hashOdd := sha1 odd
  (List.range 20).flatMap
    (fun i => [getByte hashEven i, getByte hashOdd i])

/-- The session-key step: store `A` (decoded from its wire
bytes), apply the P-SRP-10 guard, and on acceptance derive `K`
through P-SRP-11, P-SRP-12, and P-SRP-13 (Rust
`calculate_session_key`, srp.rs:183-195; C++
`CalculateSessionKey` + the caller's `HashSessionKey`,
SRP6.cpp:69-88 with AuthSocket.cpp:598). The second component
is the acceptance verdict, Rust's return value. Note the order,
faithful on both sides: `A` is stored before the guard runs,
so the rejected arm still carries the presented `A` with `K`
untouched — unobservable past the caller arms (EXC-SRP-3), but
kept exact. -/
def calculateSessionKey (sha1 : List Nat → List Nat)
    (sess : Session) (aBytes : List Nat) : Session × Bool :=
  let a := fromBytesLe aBytes
  let sess := { sess with a := a }
  if aAccepted a then
    let u := scramblerU sha1 a sess.publicB
    let sVal := sessionValueS a sess.v u sess.b
    ({ sess with k := hashSessionKey sha1 sVal }, true)
  else
    (sess, false)

/-! ## Proofs -/

/-- P-SRP-14 (constant): `t3`, the bytewise xor of
`SHA1(feed N)` and `SHA1(feed g)` read as a little-endian
integer (Rust srp.rs:200-205; C++ SRP6.cpp:48-55). -/
def proofT3 (sha1 : List Nat → List Nat) : Nat :=
  fromBytesLe
    (xorBytes (sha1 (feed primeN)) (sha1 (feed generatorG)))

/-- P-SRP-14: the expected client proof
`M = SHA1(feed t3 || SHA1(user) || feed s || feed A || feed B
|| feed K)`, returned as digest bytes (Rust `calculate_proof`,
srp.rs:198-215; C++ `CalculateProof`, SRP6.cpp:44-67). The
username hashes exactly as sent on the wire — no uppercasing
here, unlike `shaPassHash` (main.rs:1358 passes the session
login; AuthSocket.cpp:599 passes `m_login`). `K` enters through
the integer round trip `feed (fromBytesLe k)`, so trailing zero
bytes of the 40-byte key strip out of the feed (srp.rs:213;
the C++ `BigNumber` feed, SRP6.cpp:63) — a shared knife-edge,
not a divergence. -/
def expectedProofM (sha1 : List Nat → List Nat)
    (username : List Nat) (sess : Session) : List Nat :=
  sha1Of sha1
    [feed (proofT3 sha1), sha1 username, feed sess.s,
     feed sess.a, feed sess.publicB, feed (fromBytesLe sess.k)]

/-- Store the expected proof into the session (Rust
`calculate_proof` as a mutation, srp.rs:198; C++ `M.SetBinary`,
SRP6.cpp:66 — C++ keeps `M` as an integer from here, Rust as
the digest bytes; the two readings meet again at P-SRP-15 and
P-SRP-16). -/
def calculateProof (sha1 : List Nat → List Nat)
    (sess : Session) (username : List Nat) : Session :=
  { sess with m := expectedProofM sha1 username sess }

/-- P-SRP-15: proof comparison, true exactly when the client's
`M1` equals the computed `M` (Rust `proof_matches`,
srp.rs:219-221, called positively at main.rs:1401).

Characterized trap, not a divergence: C++ `Proof` returns
false on a match (SRP6.cpp:156-164 — its own header comment at
SRP6.h:74-79 claims the opposite) and the caller negates it
(AuthSocket.cpp:639). The comparisons also differ in shape:
C++ compares `M.AsByteArray(20)` (padded little-endian of the
integer) against the wire bytes, Rust compares the two 20-byte
digest arrays. They agree on every input, because padding to
20 restores exactly the trailing zero bytes the integer form
dropped. This definition is the Rust (true-on-match) reading. -/
def proofMatches (sess : Session) (clientM1 : List Nat) : Bool :=
  sess.m == clientM1

/-- P-SRP-16: the server proof `M2 = SHA1(feed A || feed M ||
feed K)` (Rust `finalize`, srp.rs:225-231; C++ `Finalize`,
SRP6.cpp:168-175). Both `M` and `K` feed through the integer
round trip, so trailing zero digest bytes strip on both sides
alike — the knife-edge shared with P-SRP-14. -/
def serverProofM2 (sha1 : List Nat → List Nat) (sess : Session) :
    List Nat :=
  sha1Of sha1
    [feed sess.a, feed (fromBytesLe sess.m),
     feed (fromBytesLe sess.k)]

/-- The strong session key as stored in `account.sessionkey`:
unpadded hex (nibbles) of the little-endian `K` value (Rust
`session_key_hex`, srp.rs:242-244, written at main.rs:1435; C++
`GetStrongSessionKey().AsHexStr()`, AuthSocket.cpp:704). The
40-byte form itself is `sess.k` (`session_key_bytes`,
srp.rs:235-237). -/
def sessionKeyHex (sess : Session) : List Nat :=
  toHexNibbles (fromBytesLe sess.k)

/-- Four-byte little-endian wire write of a value's low 32 bits
(Rust `PacketWriter::write_u32_le`, used by the proof-success
builder at auth.rs:243-248; C++ struct fields in
AuthSocket.cpp:166-188). Padding to four bytes and masking at
decode elsewhere make the low-word truncation exact for the
constants written here. -/
def u32Le (n : Nat) : List Nat :=
  toBytesLePadded n 4

/-- Two-byte little-endian wire write (Rust `write_u16_le`,
auth.rs:245 and :249). -/
def u16Le (n : Nat) : List Nat :=
  toBytesLePadded n 2

/-- A proof-stage bare failure or status: command then one
result byte (Rust `build_logon_failure`, auth.rs:222-224; the
C++ proof handlers assemble the same pair, e.g.
AuthSocket.cpp:646-647 and :926-927). Also carries the
reconnect success reply (P-SRP-18 tail). -/
def logonFailure (cmd error : Nat) : List Nat :=
  [cmd % 256, error % 256]

/-- P-SRP-20: the logon proof success response by client
build — command, zero, `M2`, then survey id (builds below
6299), plus login flags (below 8089), or the `PROPASS` account
flags first (from 8089). Build 5875 (the 1.12.1 client) always
takes the first form (Rust `build_logon_proof_success`,
auth.rs:237-252; C++ `GenerateLogonProofResponse`,
AuthSocket.cpp:156-195). -/
def logonProofSuccess (build : Nat) (m2 : List Nat) : List Nat :=
  let head := [cmdLogonProof, 0] ++ m2
  if build < 6299 then head ++ u32Le 0
  else if build < 8089 then head ++ u32Le 0 ++ u16Le 0
  else head ++ u32Le accountFlagPropass ++ u32Le 0 ++ u16Le 0

/-- P-SRP-21: the wrong-password reply — proof command with
`WOW_FAIL_UNKNOWN_ACCOUNT`, plus two zero bytes on builds past
6005 (Rust main.rs:1499-1503; C++ AuthSocket.cpp:761-769). The
autoban bookkeeping ahead of the reply is handler state outside
this seam; the reply bytes are the pinned observable. -/
def wrongPasswordReply (build : Nat) : List Nat :=
  let base := logonFailure cmdLogonProof wowFailUnknownAccount
  if build > 6005 then base ++ [0, 0] else base

/-- Outcome of one logon proof attempt, as data. The reply
bytes ride the arms that send any; `closeRejectA` sends nothing
and closes (the Rust arm under EXC-SRP-3). -/
inductive LogonProofOutcome where
  /-- Degenerate `A`: no reply, connection closed. -/
  | closeRejectA
  /-- Proof or PIN failure: the wrong-password reply is sent. -/
  | wrongPassword (reply : List Nat)
  /-- Version check failure after a good proof: reply sent. -/
  | versionInvalid (reply : List Nat)
  /-- Authenticated: success reply sent, session key stored in
  hex (nibble) form. -/
  | authenticated (reply : List Nat) (storedKeyHex : List Nat)
deriving DecidableEq

/-- One logon proof attempt end to end, in handler order:
session-key step, proof computation, proof-and-PIN verdict,
version verdict, then success (Rust `handle_logon_proof` core,
main.rs:1345-1458; C++ `_HandleLogonProof__PostRecv`,
AuthSocket.cpp:577-771). The PIN result and the version result
enter as `Bool` inputs (their bodies are outside this seam;
P-SRP-22 for the latter). Geolock, autoban, and database
writes are handler state: the stored-key hex is returned as
data on the success arm instead. A missing session (Rust's
`srp.take()` empty arm, main.rs:1345-1347) cannot arise here —
the session is an argument.

EXC-SRP-3 (named at `closeRejectA`): on degenerate `A`, Rust
closes the connection with no reply (main.rs:1348-1357). C++
logs and returns without replying, closing, or re-arming the
read (AuthSocket.cpp:592-596) — the socket hangs until timeout.
The observable difference is prompt close versus hang; neither
side sends a byte. Modeled as Rust behaves. -/
def logonProofStep (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat)
    (pinOk versionOk : Bool) (build : Nat) :
    LogonProofOutcome × Session :=
  let (sess, accepted) := calculateSessionKey sha1 sess aBytes
  if !accepted then
    (LogonProofOutcome.closeRejectA, sess)
  else
    let sess := calculateProof sha1 sess username
    if !(proofMatches sess clientM1 && pinOk) then
      (LogonProofOutcome.wrongPassword (wrongPasswordReply build),
       sess)
    else if !versionOk then
      (LogonProofOutcome.versionInvalid
        (logonFailure cmdLogonProof wowFailVersionInvalid), sess)
    else
      (LogonProofOutcome.authenticated
        (logonProofSuccess build (serverProofM2 sha1 sess))
        (sessionKeyHex sess), sess)

/-! ## Reconnect -/

/-- A `random_biguint` value from its random bytes (Rust
main.rs:932-942; forced big-endian decode, EXC-SRP-6 class —
see `forcedRandomValue`). In-scope uses: the 16-byte reconnect
value below. The other use (PIN salt, main.rs:1263) is outside
this seam but takes the same shape. -/
def randomBiguint (randBytes : List Nat) : Nat :=
  forcedRandomValue randBytes

/-- P-SRP-17: the reconnect challenge exchange. The server
draws a 16-byte value (Rust main.rs:1119 through
`randomBiguint`; C++ `m_reconnectProof.SetRand(16 * 8)`,
AuthSocket.cpp:874) and sends command, zero, its 16-byte
little-endian padded form, then the version-challenge bytes
(Rust main.rs:1120-1125; C++ AuthSocket.cpp:875-876). The first
component is the retained value, the second the wire packet.
The stored session key is loaded alongside (main.rs:1117;
AuthSocket.cpp:864) — a missing account row closes before any
packet on both sides (main.rs:1132-1141; AuthSocket.cpp:856-861),
handler state outside this definition. -/
def reconnectChallenge (rand16 : List Nat) :
    Nat × List Nat :=
  let value := randomBiguint rand16
  (value,
   [cmdReconnectChallenge, 0] ++
     toBytesLePadded value 16 ++ versionChallenge)

/-- P-SRP-18 (guards): the reconnect proof is only evaluated
with a nonempty login and both big values present and nonzero
(Rust main.rs:1566-1574 — key loaded, login nonempty, proof
value and key each nonzero; C++ AuthSocket.cpp:901 — login
nonempty and each value's byte length nonzero, which for an
integer is the same test as nonzero). Any guard failure closes
with no reply on both sides (C++ returns into a dead
continuation — a hang of the EXC-SRP-3 shape rather than its own
named divergence, since the inventory scored only the
version arm, EXC-SRP-4). -/
def reconnectGuard (login : List Nat) (proofValue : Nat)
    (strongKey : Option Nat) : Bool :=
  match strongKey with
  | none => false
  | some key => !login.isEmpty && proofValue != 0 && key != 0

/-- P-SRP-18: reconnect proof verification — true exactly when
`SHA1(login || feed t1 || feed proof || feed K)` equals the
client's `R2`, where `t1` is the client's 16 bytes `R1` read
little-endian and the login feeds as raw bytes (Rust
`verify_reconnect_proof`, srp.rs:271-286; C++
AuthSocket.cpp:904-914). As everywhere in this seam, the
integer feeds are minimal, so trailing zeros of `R1`, the
server value, or `K` strip before hashing on both sides. -/
def verifyReconnectProof (sha1 : List Nat → List Nat)
    (login r1 : List Nat) (proofValue strongKey : Nat)
    (r2 : List Nat) : Bool :=
  sha1Of sha1
      [login, feed (fromBytesLe r1), feed proofValue,
       feed strongKey] ==
    r2

/-- Outcome of one reconnect proof attempt, as data. Only the
success arm sends a reply; the three close arms differ in
which check produced them. -/
inductive ReconnectOutcome where
  /-- Guard failure: no reply, connection closed (or, in C++,
  left hanging — see `reconnectGuard`). -/
  | closeGuard
  /-- Digest mismatch: no reply, connection closed. -/
  | closeInvalid
  /-- Version failure: no reply, connection closed — the Rust
  arm under EXC-SRP-4. -/
  | closeVersionSilent
  /-- Authenticated: the two-byte success reply is sent. -/
  | authenticated (reply : List Nat)
deriving DecidableEq

/-- One reconnect proof attempt end to end, in handler order:
guards, digest check, version check, success reply (Rust
`handle_reconnect_proof`, main.rs:1558-1608; C++
`_HandleReconnectProof`, AuthSocket.cpp:883-940). The version
result enters as a `Bool` (P-SRP-22 body outside this seam);
on the reconnect path both sides check it against the zero
integrity hash, which is part of that outside body.

EXC-SRP-4 (named at `closeVersionSilent`): on version
mismatch Rust closes with no reply (main.rs:1595-1601,
commented as deliberate there). C++ builds the
`WOW_FAIL_VERSION_INVALID` packet and never sends it, then
returns without re-arming (AuthSocket.cpp:916-922) — a dead
packet and a hang. Observable difference: prompt close versus
hang; neither sends a byte. The digest-mismatch arm, by
contrast, closes explicitly on both sides (main.rs:1582-1590;
AuthSocket.cpp:933-938) and is not a divergence. -/
def reconnectProofStep (sha1 : List Nat → List Nat)
    (login r1 r2 : List Nat) (proofValue : Nat)
    (strongKey : Option Nat) (versionOk : Bool) :
    ReconnectOutcome :=
  if !reconnectGuard login proofValue strongKey then
    ReconnectOutcome.closeGuard
  else
    match strongKey with
    | none => ReconnectOutcome.closeGuard
    | some key =>
      if !verifyReconnectProof sha1 login r1 proofValue key r2 then
        ReconnectOutcome.closeInvalid
      else if !versionOk then
        ReconnectOutcome.closeVersionSilent
      else
        ReconnectOutcome.authenticated
          (logonFailure cmdReconnectProof wowSuccess)

end AzerothSpec.Srp
