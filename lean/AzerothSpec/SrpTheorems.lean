import Mathlib.Tactic
import AzerothSpec.Srp

/-!
SRP6 logon handshake theorems (SRP seam JEF-327, slice JEF-365) —
proven properties of the model in `AzerothSpec.Srp` (reqs
P-SRP-1..P-SRP-23, `agent-docs/spec-mapping.md`).

Every theorem here is about the Lean model only. SHA-1 stays an
oracle input: hash-consuming theorems quantify over every
`sha1 : List Nat → List Nat`, and no result assumes any property of
SHA-1 itself (collision resistance, digest length, or otherwise)
beyond hypotheses stated in the theorem. Nothing assumes anything
about Rust or C++ code; fidelity of the model to `srp.rs` is
established by the vector DRT (a later slice), not here.

Centerpieces: session-key agreement — the server's `sessionValueS`
equals the client-side value `clientSessionValueS` below when the
client presents `clientPublicA a = g^a mod N` against verifier
`v = g^x mod N`, so both sides feed the same `S` into
`hashSessionKey` and derive the same `K` (`session_agreement_core`,
`session_key_agreement`, the instantiated
`verifier_session_agreement`, and the end-to-end
`calculateSessionKey_client_agreement` family) — and every
rejection edge the Rust handler enforces: the degenerate-`A`
guard, proof/PIN mismatch, version failure, and the broken-row
database gate (`calculateSessionKey_rejected`,
`logonProofStep_*`, `reconnectProofStep_*`, `dbGate_rejects_*`).

Named exceptions stay named, never closed. Where Rust and the C++
oracle diverge (EXC-SRP-1..EXC-SRP-6), the theorems pin the modeled
Rust side only and say so at the theorem: uppercased bytes taken as
given (EXC-SRP-1, `shaPassHash_congr`), zero-salt compute-through
(EXC-SRP-2, `calculateVerifier_zero_salt`), the silent `A`-reject
close (EXC-SRP-3, `logonProofStep_rejectA`), the silent reconnect
version close (EXC-SRP-4, `reconnectProofStep_version_silent`),
integer-compare password checks on garbage/padded hex (EXC-SRP-5,
`passwordMatchesVerifier_*`), and forced random bytes (EXC-SRP-6,
`forcedRandomValue_odd`).

The two client fixtures below are theorem-side only (the 1.12.1
client is not part of the model): `clientPublicA a = g^a mod N`,
and the client's session value in reduced form. The client
computes `(B - 3v) ^ (a + u*x) mod N`; `hostPublicB_modEq` proves
`B ≡ 3v + g^b (mod N)`, so the reduced base is `g^b mod N`, which
is the form `clientSessionValueS` takes. The model file stays
import-free; only this proofs file depends on Mathlib tactics.
Axiom audit for every theorem below lives in
`AzerothSpec.SrpAxiomAudit` (`#print axioms`).
-/
namespace AzerothSpec.Srp

/-- Theorem-side client fixture: the client public ephemeral
`A = g^a mod N` for client secret `a`. -/
def clientPublicA (a : Nat) : Nat :=
  modPow generatorG a primeN

/-- Theorem-side client fixture: the client session value
`S = (g^b mod N) ^ (a + u*x) mod N` — the client's
`(B - 3v) ^ (a + u*x)` with the base reduced via
`hostPublicB_modEq`. -/
def clientSessionValueS (b a u x : Nat) : Nat :=
  modPow (modPow generatorG b primeN) (a + u * x) primeN

/-! ## Encode substrate: byte round trips -/

/-- Helper: `n < B ^ (n + 1)` for bases from 2, the bound that
makes the fuel loops' `n + 1` fuel sufficient. -/
theorem lt_pow_succ_self (B n : Nat) (hB : 2 ≤ B) : n < B ^ (n + 1) := by
  calc n < 2 ^ n := Nat.lt_two_pow_self
    _ ≤ B ^ n := Nat.pow_le_pow_left hB n
    _ ≤ B ^ (n + 1) := by
        rw [pow_succ]
        exact Nat.le_mul_of_pos_right _ (by omega)

/-- P-SRP-3: the empty byte list decodes to zero. -/
theorem fromBytesLe_nil : fromBytesLe ([] : List Nat) = 0 := rfl

/-- P-SRP-3: little-endian decode, head byte first (each byte
masked to its low eight bits). -/
theorem fromBytesLe_cons (b : Nat) (bs : List Nat) :
    fromBytesLe (b :: bs) = b % 256 + 256 * fromBytesLe bs := rfl

/-- P-SRP-3: decode of a singleton byte list. -/
theorem fromBytesLe_singleton (b : Nat) : fromBytesLe [b] = b % 256 := by
  rw [fromBytesLe_cons, fromBytesLe_nil]
  simp

/-- P-SRP-3: decode splits over append at the first part's byte
width — the algebra behind trailing-zero (padding) invariance. -/
theorem fromBytesLe_append (xs ys : List Nat) :
    fromBytesLe (xs ++ ys) =
      fromBytesLe xs + 256 ^ xs.length * fromBytesLe ys := by
  induction xs with
  | nil => simp [fromBytesLe]
  | cons b bs ih =>
      rw [List.cons_append, fromBytesLe_cons, ih, fromBytesLe_cons]
      simp only [List.length_cons, pow_succ]
      ring

/-- P-SRP-2/P-SRP-3: trailing zero bytes decode to nothing. -/
theorem fromBytesLe_replicate_zero (k : Nat) :
    fromBytesLe (List.replicate k 0) = 0 := by
  induction k with
  | zero => rfl
  | succ k ih => rw [List.replicate_succ, fromBytesLe_cons, ih]

/-- Fuel-loop equation: one step of `toBytesLeGo` on a successor
value emits the low byte and recurses on the quotient. -/
theorem toBytesLeGo_succ_succ (f m : Nat) :
    toBytesLeGo (f + 1) (m + 1) =
      ((m + 1) % 256) :: toBytesLeGo f ((m + 1) / 256) := rfl

/-- Fuel-loop correctness: with fuel covering the value's byte
width, decode of the emission is the value. -/
theorem toBytesLeGo_spec : ∀ (fuel n : Nat), n < 256 ^ fuel →
    fromBytesLe (toBytesLeGo fuel n) = n := by
  intro fuel
  induction fuel with
  | zero =>
      intro n hn
      have h0 : n = 0 := by simpa using hn
      subst h0
      rfl
  | succ f ih =>
      intro n hn
      cases n with
      | zero => rfl
      | succ m =>
          rw [toBytesLeGo_succ_succ, fromBytesLe_cons]
          have hdiv : (m + 1) / 256 < 256 ^ f := by
            rw [Nat.div_lt_iff_lt_mul (by norm_num : 0 < 256)]
            calc m + 1 < 256 ^ (f + 1) := hn
              _ = 256 ^ f * 256 := by rw [pow_succ]
          rw [ih _ hdiv]
          omega

/-- P-SRP-1/P-SRP-3: minimal little-endian encoding round-trips
through the decoder, for every value. -/
theorem fromBytesLe_toBytesLe (n : Nat) : fromBytesLe (toBytesLe n) = n :=
  toBytesLeGo_spec (n + 1) n (lt_pow_succ_self 256 n (by norm_num))

/-- P-SRP-1: zero encodes to zero bytes — the fact the verifier's
leading feed depends on (P-SRP-7). -/
theorem toBytesLe_zero : toBytesLe 0 = [] := by decide

/-- P-SRP-1: encoding pins at byte boundaries. -/
theorem toBytesLe_pins :
    toBytesLe 1 = [1] ∧ toBytesLe 255 = [255] ∧
      toBytesLe 256 = [0, 1] ∧ toBytesLe 258 = [2, 1] := by decide

/-- P-SRP-1: every emitted element of the fuel loop is a byte. -/
theorem mem_toBytesLeGo_lt : ∀ (fuel n b : Nat),
    b ∈ toBytesLeGo fuel n → b < 256 := by
  intro fuel
  induction fuel with
  | zero => intro n b hb; simp [toBytesLeGo] at hb
  | succ f ih =>
      intro n b hb
      cases n with
      | zero => simp [toBytesLeGo] at hb
      | succ m =>
          rw [toBytesLeGo_succ_succ] at hb
          rcases List.mem_cons.mp hb with rfl | hb
          · exact Nat.mod_lt _ (by norm_num)
          · exact ih _ _ hb

/-- P-SRP-1: every byte of a minimal encoding is below 256. -/
theorem mem_toBytesLe_lt {n b : Nat} (hb : b ∈ toBytesLe n) : b < 256 :=
  mem_toBytesLeGo_lt _ _ _ hb

/-- P-SRP-1: the SHA-1 feed is the minimal encoding itself. -/
theorem feed_eq (n : Nat) : feed n = toBytesLe n := rfl

/-- P-SRP-1/P-SRP-7: feeding zero feeds no bytes. -/
theorem feed_zero : feed 0 = [] := toBytesLe_zero

/-- P-SRP-2: padded length is the wider of the minimum and the
minimal length. -/
theorem toBytesLePadded_length (n k : Nat) :
    (toBytesLePadded n k).length = max k (toBytesLe n).length := by
  unfold toBytesLePadded
  simp only [List.length_append, List.length_replicate]
  omega

/-- P-SRP-2: padding reaches at least the minimum size. -/
theorem toBytesLePadded_length_ge (n k : Nat) :
    k ≤ (toBytesLePadded n k).length := by
  rw [toBytesLePadded_length]
  exact le_max_left _ _

/-- P-SRP-2/P-SRP-3: padded encodings decode back to the value,
for every minimum size. -/
theorem fromBytesLe_toBytesLePadded (n k : Nat) :
    fromBytesLe (toBytesLePadded n k) = n := by
  unfold toBytesLePadded
  rw [fromBytesLe_append, fromBytesLe_replicate_zero,
    fromBytesLe_toBytesLe]
  simp

/-- P-SRP-2: a zero minimum is the minimal encoding. -/
theorem toBytesLePadded_zero (n : Nat) :
    toBytesLePadded n 0 = toBytesLe n := by
  unfold toBytesLePadded
  simp

/-- The ordered-parts hash of no parts hashes the empty input. -/
theorem sha1Of_nil (sha1 : List Nat → List Nat) :
    sha1Of sha1 [] = sha1 [] := rfl

/-- The ordered-parts hash of one part hashes that part. -/
theorem sha1Of_singleton (sha1 : List Nat → List Nat) (p : List Nat) :
    sha1Of sha1 [p] = sha1 p := by simp [sha1Of]

/-- The ordered-parts hash of two parts hashes their
concatenation, in order. -/
theorem sha1Of_pair (sha1 : List Nat → List Nat) (p q : List Nat) :
    sha1Of sha1 [p, q] = sha1 (p ++ q) := by simp [sha1Of]

/-! ## Encode substrate: hex round trips -/

/-- Helper: folds of the shape `acc * B + d % M` are affine in
the accumulator — the append algebra for big-endian decoders. -/
theorem foldl_acc_mul_add (B M : Nat) (l : List Nat) (acc : Nat) :
    l.foldl (fun a d => a * B + d % M) acc =
      acc * B ^ l.length + l.foldl (fun a d => a * B + d % M) 0 := by
  induction l generalizing acc with
  | nil => simp
  | cons d ds ih =>
      rw [List.foldl_cons, List.foldl_cons, ih, ih (acc := 0 * B + d % M)]
      simp [List.length_cons, pow_succ]
      ring

/-- P-SRP-4: the empty nibble list decodes to zero. -/
theorem fromHexNibbles_nil : fromHexNibbles ([] : List Nat) = 0 := rfl

/-- P-SRP-4: hex decode splits over append at the second part's
nibble width. -/
theorem fromHexNibbles_append (xs ys : List Nat) :
    fromHexNibbles (xs ++ ys) =
      fromHexNibbles xs * 16 ^ ys.length + fromHexNibbles ys := by
  unfold fromHexNibbles
  rw [List.foldl_append, foldl_acc_mul_add]

/-- P-SRP-4: a single nibble decodes to its low four bits. -/
theorem fromHexNibbles_singleton (d : Nat) :
    fromHexNibbles [d] = d % 16 := by simp [fromHexNibbles]

/-- P-SRP-4: leading zero nibbles carry no value. This is the
integer-compare half of EXC-SRP-5 (padded stored hex still
matches on the Rust side); named here, never closed. -/
theorem fromHexNibbles_cons_zero (ns : List Nat) :
    fromHexNibbles (0 :: ns) = fromHexNibbles ns := by
  have h := fromHexNibbles_append [0] ns
  simpa [fromHexNibbles_singleton] using h

/-- Fuel-loop equation: one step of `toHexGo` on a successor
value appends the low nibble after the quotient's digits. -/
theorem toHexGo_succ_succ (f m : Nat) :
    toHexGo (f + 1) (m + 1) =
      toHexGo f ((m + 1) / 16) ++ [(m + 1) % 16] := rfl

/-- Fuel-loop correctness: with fuel covering the value's nibble
width, decode of the emission is the value. -/
theorem toHexGo_spec : ∀ (fuel n : Nat), n < 16 ^ fuel →
    fromHexNibbles (toHexGo fuel n) = n := by
  intro fuel
  induction fuel with
  | zero =>
      intro n hn
      have h0 : n = 0 := by simpa using hn
      subst h0
      rfl
  | succ f ih =>
      intro n hn
      cases n with
      | zero => rfl
      | succ m =>
          rw [toHexGo_succ_succ, fromHexNibbles_append,
            fromHexNibbles_singleton]
          have hdiv : (m + 1) / 16 < 16 ^ f := by
            rw [Nat.div_lt_iff_lt_mul (by norm_num : 0 < 16)]
            calc m + 1 < 16 ^ (f + 1) := hn
              _ = 16 ^ f * 16 := by rw [pow_succ]
          rw [ih _ hdiv]
          simp only [List.length_singleton, pow_one]
          omega

/-- P-SRP-4: unpadded big-endian hex round-trips through the
decoder, for every value. -/
theorem fromHexNibbles_toHexNibbles (n : Nat) :
    fromHexNibbles (toHexNibbles n) = n := by
  by_cases h0 : n = 0
  · subst h0; rfl
  · unfold toHexNibbles
    rw [ite_eq_right h0]
    exact toHexGo_spec _ _ (lt_pow_succ_self 16 n (by norm_num))

/-- P-SRP-4: zero is the single nibble `0`. -/
theorem toHexNibbles_zero : toHexNibbles 0 = [0] := rfl

/-- P-SRP-4: every emitted element of the fuel loop is a
nibble. -/
theorem mem_toHexGo_lt : ∀ (fuel n b : Nat),
    b ∈ toHexGo fuel n → b < 16 := by
  intro fuel
  induction fuel with
  | zero => intro n b hb; simp [toHexGo] at hb
  | succ f ih =>
      intro n b hb
      cases n with
      | zero => simp [toHexGo] at hb
      | succ m =>
          rw [toHexGo_succ_succ] at hb
          rcases List.mem_append.mp hb with hb | hb
          · exact ih _ _ hb
          · simp only [List.mem_singleton] at hb
            subst hb
            exact Nat.mod_lt _ (by norm_num)

/-- P-SRP-4: every nibble of an unpadded hex encoding is below
16. -/
theorem mem_toHexNibbles_lt {n b : Nat} (hb : b ∈ toHexNibbles n) :
    b < 16 := by
  by_cases h0 : n = 0
  · subst h0
    simp only [toHexNibbles_zero, List.mem_singleton] at hb
    omega
  · unfold toHexNibbles at hb
    rw [ite_eq_right h0] at hb
    exact mem_toHexGo_lt _ _ _ hb

/-- P-SRP-4: parse failure stays failure; a present nibble list
parses to its fold value. -/
theorem parseHex_pins (ns : List Nat) :
    parseHex none = none ∧
      parseHex (some ns) = some (fromHexNibbles ns) := by
  simp [parseHex]

/-- Parse-or-zero of a failed parse is zero. -/
theorem hexOrZero_none : hexOrZero none = 0 := rfl

/-- Parse-or-zero of a present list is its value. -/
theorem hexOrZero_some (ns : List Nat) :
    hexOrZero (some ns) = fromHexNibbles ns := rfl

/-- P-SRP-4: parse-or-zero recovers a value from its own
unpadded hex encoding. -/
theorem hexOrZero_some_toHexNibbles (n : Nat) :
    hexOrZero (some (toHexNibbles n)) = n := by
  rw [hexOrZero_some, fromHexNibbles_toHexNibbles]

/-- EXC-SRP-5 substrate: a padded stored value parses to the
same integer as the unpadded one (Rust integer compare); the
divergence stays named, never closed. -/
theorem hexOrZero_cons_zero (ns : List Nat) :
    hexOrZero (some (0 :: ns)) = hexOrZero (some ns) := by
  rw [hexOrZero_some, hexOrZero_some, fromHexNibbles_cons_zero]

/-- P-SRP-23 substrate: `parseNonzeroHex` succeeds exactly on
present parses with nonzero value. -/
theorem parseNonzeroHex_eq_some_iff (hex : Option (List Nat))
    (v : Nat) :
    parseNonzeroHex hex = some v ↔
      parseHex hex = some v ∧ v ≠ 0 := by
  unfold parseNonzeroHex
  cases hp : parseHex hex with
  | none => simp
  | some w =>
      by_cases hw : w = 0
      · subst hw; simp
      · have hfil : Option.filter (fun v => v != 0) (some w) =
            some w := by simp [hw]
        rw [hfil]
        constructor
        · intro h
          rw [Option.some.injEq] at h
          subst h
          exact ⟨rfl, hw⟩
        · rintro ⟨h, -⟩
          exact h

/-- P-SRP-23 substrate: `parseNonzeroHex` fails exactly on
unparseable or zero values. -/
theorem parseNonzeroHex_eq_none_iff (hex : Option (List Nat)) :
    parseNonzeroHex hex = none ↔
      parseHex hex = none ∨ parseHex hex = some 0 := by
  unfold parseNonzeroHex
  cases hp : parseHex hex with
  | none => simp
  | some w =>
      by_cases hw : w = 0
      · subst hw; simp
      · simp [hw]

/-- Fixed-width byte hex uses exactly two nibbles per byte. -/
theorem bytesToHexNibbles_length (bs : List Nat) :
    (bytesToHexNibbles bs).length = 2 * bs.length := by
  induction bs with
  | nil => rfl
  | cons b bs _ih => simp [bytesToHexNibbles]; ring

/-- Every element of fixed-width byte hex is a nibble. -/
theorem mem_bytesToHexNibbles_lt {bs : List Nat} {b : Nat}
    (hb : b ∈ bytesToHexNibbles bs) : b < 16 := by
  unfold bytesToHexNibbles at hb
  obtain ⟨byte, -, hb2⟩ := List.mem_flatMap.mp hb
  simp only [List.mem_cons, List.not_mem_nil, or_false] at hb2
  have hlt : byte % 256 < 256 := Nat.mod_lt _ (by norm_num)
  rcases hb2 with rfl | rfl <;> omega

/-! ## Encode substrate: modular exponentiation -/

/-- Fuel-loop equation: one square-and-multiply step of
`modPowGo`. -/
theorem modPowGo_succ (m f b e acc : Nat) :
    modPowGo m (f + 1) b e acc =
      if e = 0 then acc % m
      else
        modPowGo m f ((b * b) % m) (e / 2)
          (if e % 2 = 1 then (acc * b) % m else acc) := rfl

/-- Fuel-loop correctness: with fuel covering the exponent's bit
width, `modPowGo` is reduced multiplication by the power. -/
theorem modPowGo_spec : ∀ (fuel b e acc m : Nat), e < 2 ^ fuel →
    modPowGo m fuel b e acc = (acc * b ^ e) % m := by
  intro fuel
  induction fuel with
  | zero =>
      intro b e acc m he
      have h0 : e = 0 := by simpa using he
      subst h0
      simp [modPowGo]
  | succ f ih =>
      intro b e acc m he
      by_cases he0 : e = 0
      · subst he0
        rw [modPowGo_succ]
        simp
      · rw [modPowGo_succ, ite_eq_right he0]
        have hdiv : e / 2 < 2 ^ f := by
          rw [Nat.div_lt_iff_lt_mul (by norm_num : 0 < 2)]
          calc e < 2 ^ (f + 1) := he
            _ = 2 ^ f * 2 := by rw [pow_succ]
        rw [ih _ _ _ _ hdiv]
        have hbase : ((b * b) % m) ^ (e / 2) ≡ (b * b) ^ (e / 2) [MOD m] :=
          Nat.ModEq.pow _ (Nat.mod_modEq (b * b) m)
        have hpow : (b * b) ^ (e / 2) * b ^ (e % 2) = b ^ e := by
          have h1 : (b * b) ^ (e / 2) = b ^ (2 * (e / 2)) := by
            rw [pow_mul']; ring_nf
          rw [h1, ← pow_add]
          congr 1
          omega
        by_cases hpar : e % 2 = 1
        · rw [ite_eq_left hpar]
          have hacc : (acc * b) % m ≡ acc * b [MOD m] :=
            Nat.mod_modEq _ _
          have hprod := Nat.ModEq.mul hacc hbase
          apply hprod.trans
          rw [hpar] at hpow
          have heq : acc * b * (b * b) ^ (e / 2) = acc * b ^ e := by
            rw [← hpow]; ring
          rw [heq]
        · have hpar0 : e % 2 = 0 := by omega
          rw [ite_eq_right hpar]
          have hprod := Nat.ModEq.mul (Nat.ModEq.refl acc) hbase
          apply hprod.trans
          rw [hpar0] at hpow
          simp only [pow_zero, mul_one] at hpow
          rw [← hpow]

/-- Modular exponentiation is the reduced power at every nonzero
modulus (the seam's only modulus is `primeN`). -/
theorem modPow_eq_pow_mod {b e m : Nat} (hm : m ≠ 0) :
    modPow b e m = b ^ e % m := by
  unfold modPow
  rw [ite_eq_right hm]
  have hlt : e < 2 ^ (e + 1) := lt_pow_succ_self 2 e le_rfl
  rw [modPowGo_spec _ _ _ _ _ hlt]
  simp

/-- Modulus zero is the total-definition arm: result `0` (both
libraries would fail; it never occurs in the seam). -/
theorem modPow_zero_modulus (b e : Nat) : modPow b e 0 = 0 := rfl

/-- `modPow` results are reduced: below any positive modulus. -/
theorem modPow_lt {b e m : Nat} (hm : 0 < m) : modPow b e m < m := by
  rw [modPow_eq_pow_mod (by omega)]
  exact Nat.mod_lt _ hm

/-- Exponent zero at `primeN` is `1`. -/
theorem modPow_zero_exp_primeN (b : Nat) :
    modPow b 0 primeN = 1 := by
  rw [modPow_eq_pow_mod (by decide), pow_zero]
  exact Nat.mod_eq_of_lt (by decide)

/-- Exponent one at `primeN` is the reduced base. -/
theorem modPow_one_exp_primeN (b : Nat) :
    modPow b 1 primeN = b % primeN := by
  rw [modPow_eq_pow_mod (by decide), pow_one]

/-- `modPow` is congruent to the unreduced power. -/
theorem modPow_modEq_pow {b e m : Nat} (hm : m ≠ 0) :
    modPow b e m ≡ b ^ e [MOD m] := by
  rw [modPow_eq_pow_mod hm]
  exact Nat.mod_modEq _ _

/-! ## Constants and byte utilities -/

/-- P-SRP-5: the prime is a 256-bit value above 1. -/
theorem primeN_bounds :
    256 ^ 31 ≤ primeN ∧ primeN < 256 ^ 32 ∧ 1 < primeN := by decide

/-- P-SRP-5: the generator is 7 and coprime to the prime — the
fact that keeps honest client ephemerals `g^a mod N` nonzero. -/
theorem primeN_coprime_generator :
    generatorG = 7 ∧ Nat.Coprime primeN generatorG := by decide

/-- Command and result byte values, as one pin. -/
theorem command_and_result_bytes :
    cmdLogonChallenge = 0 ∧ cmdLogonProof = 1 ∧
      cmdReconnectChallenge = 2 ∧ cmdReconnectProof = 3 ∧
      wowSuccess = 0 ∧ wowFailUnknownAccount = 4 ∧
      wowFailVersionInvalid = 9 ∧ wowFailFailNoaccess = 13 ∧
      saltBytes = 32 := by decide

/-- The result codes the handlers distinguish are pairwise
distinct, so no rejection arm can be read as success. -/
theorem result_bytes_distinct :
    wowSuccess ≠ wowFailUnknownAccount ∧
      wowSuccess ≠ wowFailVersionInvalid ∧
      wowSuccess ≠ wowFailFailNoaccess ∧
      wowFailUnknownAccount ≠ wowFailVersionInvalid := by decide

/-- The static version challenge is 16 bytes. -/
theorem versionChallenge_length : versionChallenge.length = 16 := rfl

/-- Byte reads past the end of the empty list are zero. -/
theorem getByte_nil (i : Nat) : getByte ([] : List Nat) i = 0 := by
  simp [getByte]

/-- Byte zero of a cons list is its head. -/
theorem getByte_zero_cons (b : Nat) (bs : List Nat) :
    getByte (b :: bs) 0 = b := rfl

/-- Byte reads at or past the length are zero — short oracle
digests stay total in the session-key interleave. -/
theorem getByte_of_length_le {bs : List Nat} {i : Nat}
    (h : bs.length ≤ i) : getByte bs i = 0 := by
  unfold getByte
  rw [List.drop_of_length_le h]
  rfl

/-- Bytewise xor stops at the shorter list. -/
theorem xorBytes_length (xs ys : List Nat) :
    (xorBytes xs ys).length = min xs.length ys.length := by
  unfold xorBytes
  rw [List.length_zipWith]

/-- Xor of a byte list with itself is all zero bytes. -/
theorem xorBytes_self (xs : List Nat) :
    xorBytes xs xs = List.replicate xs.length 0 := by
  induction xs with
  | nil => rfl
  | cons x xs ih =>
      change (List.zipWith (fun a b => Nat.xor (a % 256) (b % 256))
        (x :: xs) (x :: xs)) = _
      have hx : Nat.xor (x % 256) (x % 256) = 0 := Nat.xor_self _
      rw [List.zipWith_cons_cons, hx]
      change 0 :: xorBytes xs xs = _
      rw [ih]
      simp [List.replicate_succ]

/-! ## Big-endian decode and forced randomness (EXC-SRP-6) -/

/-- Big-endian decode splits over append at the second part's
byte width. -/
theorem fromBytesBe_append (xs ys : List Nat) :
    fromBytesBe (xs ++ ys) =
      fromBytesBe xs * 256 ^ ys.length + fromBytesBe ys := by
  unfold fromBytesBe
  rw [List.foldl_append, foldl_acc_mul_add]

/-- Big-endian decode of a cons list weights the head byte by
the tail's full width. -/
theorem fromBytesBe_cons (b : Nat) (bs : List Nat) :
    fromBytesBe (b :: bs) =
      b % 256 * 256 ^ bs.length + fromBytesBe bs := by
  have h := fromBytesBe_append [b] bs
  simpa [fromBytesBe] using h

/-- Big-endian decode is little-endian decode of the reversed
bytes — the substrate identity behind the Rust `from_bytes_be`
random buffers. -/
theorem fromBytesBe_eq_reverse (bs : List Nat) :
    fromBytesBe bs = fromBytesLe bs.reverse := by
  induction bs with
  | nil => rfl
  | cons b bs ih =>
      rw [fromBytesBe_cons, List.reverse_cons, fromBytesLe_append, ih]
      simp only [List.length_reverse, fromBytesLe_singleton]
      ring

/-- Helper: setting bit 0 by `or` makes a value odd. -/
theorem or_one_mod_two (y : Nat) : (y ||| 1) % 2 = 1 := by
  have h : (y ||| 1).testBit 0 = true := by simp
  rw [Nat.testBit_zero] at h
  exact of_decide_eq_true h

/-- Helper: a set bit 7 puts a value at or above 128. -/
theorem le_of_testBit_seven {n : Nat} (h : n.testBit 7 = true) :
    128 ≤ n := by
  by_contra hlt
  rw [Nat.not_le] at hlt
  have h2 : n.testBit 7 = false := by
    show Nat.testBit n 7 = false
    simp [Nat.testBit, Nat.shiftRight_eq_div_pow,
      Nat.div_eq_of_lt (a := n) (b := 128) hlt]
  rw [h2] at h
  exact Bool.false_ne_true h

/-- Helper: setting bit 7 by `or` puts a value at or above
128. -/
theorem or_128_ge (y : Nat) : 128 ≤ y ||| 128 := by
  apply le_of_testBit_seven
  rw [Nat.testBit_or]
  simp [Nat.testBit_succ]

/-- Forcing a mask into the first byte, on both list shapes. -/
theorem forceFirstByte_pins (mask b : Nat) (bs : List Nat) :
    forceFirstByte mask ([] : List Nat) = [] ∧
      forceFirstByte mask (b :: bs) = (b % 256 ||| mask) :: bs :=
  ⟨rfl, rfl⟩

/-- Forcing the first byte keeps the buffer length. -/
theorem forceFirstByte_length (mask : Nat) (bs : List Nat) :
    (forceFirstByte mask bs).length = bs.length := by
  cases bs with
  | nil => rfl
  | cons b bs => rfl

/-- Reversing a last-byte forcing is a first-byte forcing of the
reversed buffer (definitionally how Rust writes it). -/
theorem forceLastByte_reverse (mask : Nat) (l : List Nat) :
    (forceLastByte mask l).reverse =
      forceFirstByte mask l.reverse := by
  unfold forceLastByte
  rw [List.reverse_reverse]

/-- Forcing the last byte keeps the buffer length. -/
theorem forceLastByte_length (mask : Nat) (bs : List Nat) :
    (forceLastByte mask bs).length = bs.length := by
  unfold forceLastByte
  rw [List.length_reverse, forceFirstByte_length, List.length_reverse]

/-- The empty buffer forces to the value zero (Rust buffers are
fixed-size and never empty; the model stays total). -/
theorem forcedRandomValue_nil : forcedRandomValue [] = 0 := rfl

/-- EXC-SRP-6 (substrate pin): a forced random value from a
nonempty buffer is odd — the Rust `|= 0x01` last-byte forcing,
modeled as-is against C++ `BN_rand` (U-SRP-1 unresolved; never
closed here). -/
theorem forcedRandomValue_odd {bs : List Nat} (hne : bs ≠ []) :
    forcedRandomValue bs % 2 = 1 := by
  unfold forcedRandomValue
  rw [fromBytesBe_eq_reverse, forceLastByte_reverse]
  have hL : (forceFirstByte 0x80 bs).reverse ≠ [] := by
    cases bs with
    | nil => exact absurd rfl hne
    | cons b rest => simp [forceFirstByte, List.reverse_cons]
  obtain ⟨c, cs, hc⟩ := List.exists_cons_of_ne_nil hL
  rw [hc]
  change fromBytesLe (((c % 256) ||| 0x01) :: cs) % 2 = 1
  rw [fromBytesLe_cons]
  have h1 : ((c % 256 ||| 0x01) % 256) % 2 = 1 := by
    rw [Nat.mod_mod_of_dvd _ (by norm_num : (2 : Nat) ∣ 256)]
    exact or_one_mod_two _
  omega

/-! ## Verifier -/

/-- P-SRP-9: salt generation is the forced-random substrate
over the caller's bytes (EXC-SRP-6 class; see
`forcedRandomValue_odd`). -/
theorem generateSalt_eq (rand32 : List Nat) :
    generateSalt rand32 = forcedRandomValue rand32 := rfl

/-- P-SRP-9/EXC-SRP-6: a generated salt from a nonempty random
buffer is odd, as Rust forces it (never closed). -/
theorem generateSalt_odd {rand32 : List Nat} (hne : rand32 ≠ []) :
    generateSalt rand32 % 2 = 1 :=
  forcedRandomValue_odd hne

/-- P-SRP-6: the identity hash renders two nibbles per digest
byte, whatever the oracle returns. -/
theorem shaPassHash_length (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat) :
    (shaPassHash sha1 userUpper passUpper).length =
      2 * (sha1 (userUpper ++ [58] ++ passUpper)).length := by
  unfold shaPassHash
  exact bytesToHexNibbles_length _

/-- P-SRP-6: under the 20-byte oracle contract at this input,
the identity hash is 40 nibbles. The contract is a hypothesis
here, not an assumption about SHA-1. -/
theorem shaPassHash_length_of_digest20 (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat)
    (h : (sha1 (userUpper ++ [58] ++ passUpper)).length = 20) :
    (shaPassHash sha1 userUpper passUpper).length = 40 := by
  rw [shaPassHash_length, h]

/-- EXC-SRP-1 (named here, never closed): the model hashes the
already-uppercased bytes as given — equal `user:pass` byte
strings give equal identity hashes, and the Rust/C++ uppercase
divergence lives entirely in how those inputs are produced,
outside the model. -/
theorem shaPassHash_congr (sha1 : List Nat → List Nat)
    {u1 p1 u2 p2 : List Nat}
    (h : u1 ++ [58] ++ p1 = u2 ++ [58] ++ p2) :
    shaPassHash sha1 u1 p1 = shaPassHash sha1 u2 p2 := by
  unfold shaPassHash
  rw [h]

/-- P-SRP-7: the `mDigest` buffer is always 20 bytes, on both
the copying and the too-long arms. -/
theorem mDigestOf_length (identity : Nat) :
    (mDigestOf identity).length = 20 := by
  unfold mDigestOf
  by_cases h : (toBytesLe identity).length ≤ 20 <;> simp [h]

/-- P-SRP-7: identity zero gives the zero buffer. -/
theorem mDigestOf_zero :
    mDigestOf 0 = List.replicate 20 0 := by decide

/-- P-SRP-7: an identity with more than 20 minimal bytes copies
nothing, leaving the zero buffer (both sides guard the copy the
same way; non-canonical inputs only). -/
theorem mDigestOf_of_length_gt {identity : Nat}
    (h : 20 < (toBytesLe identity).length) :
    mDigestOf identity = List.replicate 20 0 := by
  have hnot : ¬(toBytesLe identity).length ≤ 20 := by omega
  simp [mDigestOf, hnot]

/-- P-SRP-7: at 20 minimal bytes or fewer, `mDigest` is the
reversed 20-byte padded encoding. -/
theorem mDigestOf_of_length_le {identity : Nat}
    (h : (toBytesLe identity).length ≤ 20) :
    mDigestOf identity = (toBytesLePadded identity 20).reverse := by
  simp [mDigestOf, toBytesLePadded, h]

/-- P-SRP-7: on canonical identities (20 bytes at most), reading
`mDigest` back big-endian restores the identity value — leading
zero digest bytes are restored, which is the point of the
construction. -/
theorem mDigestOf_fromBytesBe_of_le {identity : Nat}
    (h : (toBytesLe identity).length ≤ 20) :
    fromBytesBe (mDigestOf identity) = identity := by
  rw [mDigestOf_of_length_le h, fromBytesBe_eq_reverse,
    List.reverse_reverse, fromBytesLe_toBytesLePadded]

/-- P-SRP-7: the verifier exponent hashes the salt feed and the
digest buffer; the leading `feed 0` part contributes no
bytes. -/
theorem verifierX_eq (sha1 : List Nat → List Nat)
    (salt identity : Nat) :
    verifierX sha1 salt identity =
      fromBytesLe (sha1 (feed salt ++ mDigestOf identity)) := by
  simp [verifierX, sha1Of, feed_zero]

/-- P-SRP-7: the verifier is `g^x mod N` over the parse-or-zero
identity. -/
theorem calculateVerifier_eq (sha1 : List Nat → List Nat)
    (shaPassHex : Option (List Nat)) (salt : Nat) :
    calculateVerifier sha1 shaPassHex salt =
      modPow generatorG
        (verifierX sha1 salt (hexOrZero shaPassHex)) primeN := rfl

/-- P-SRP-7: every verifier is reduced below `N`. -/
theorem calculateVerifier_lt (sha1 : List Nat → List Nat)
    (shaPassHex : Option (List Nat)) (salt : Nat) :
    calculateVerifier sha1 shaPassHex salt < primeN := by
  rw [calculateVerifier_eq]
  exact modPow_lt (by decide)

/-- EXC-SRP-2 (named here, never closed): at salt zero the Rust
verifier computes through — the value is exactly the ordinary
formula at `0`, with no refusal arm. C++ refuses there; the
logon path never reaches this case (`dbGate`, P-SRP-23). -/
theorem calculateVerifier_zero_salt (sha1 : List Nat → List Nat)
    (shaPassHex : Option (List Nat)) :
    calculateVerifier sha1 shaPassHex 0 =
      modPow generatorG
        (verifierX sha1 0 (hexOrZero shaPassHex)) primeN := rfl

/-- An unparseable identity hex enters the verifier as identity
zero (Rust `unwrap_or_default`). -/
theorem calculateVerifier_none_identity (sha1 : List Nat → List Nat)
    (salt : Nat) :
    calculateVerifier sha1 none salt =
      modPow generatorG (verifierX sha1 salt 0) primeN := by
  rw [calculateVerifier_eq, hexOrZero_none]

/-- The verifier over its own unpadded identity hex is `g^x`
for `x` computed from that identity — the equation the agreement
theorems instantiate. -/
theorem calculateVerifier_some_toHexNibbles
    (sha1 : List Nat → List Nat) (identity salt : Nat) :
    calculateVerifier sha1 (some (toHexNibbles identity)) salt =
      modPow generatorG (verifierX sha1 salt identity) primeN := by
  rw [calculateVerifier_eq, hexOrZero_some_toHexNibbles]

/-- The RA/SOAP password check holds exactly when the
recomputed verifier integer equals the stored (parse-or-zero)
integer. -/
theorem passwordMatchesVerifier_iff (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat)
    (saltHex storedVHex : Option (List Nat)) :
    passwordMatchesVerifier sha1 userUpper passUpper saltHex
        storedVHex = true ↔
      calculateVerifier sha1
          (some (shaPassHash sha1 userUpper passUpper))
          (hexOrZero saltHex) =
        hexOrZero storedVHex := by
  simp [passwordMatchesVerifier]

/-- The password check passes against the unpadded hex of its
own recomputation. -/
theorem passwordMatchesVerifier_self (sha1 : List Nat → List Nat)
    (userUpper passUpper : List Nat)
    (saltHex : Option (List Nat)) :
    passwordMatchesVerifier sha1 userUpper passUpper saltHex
      (some (toHexNibbles
        (calculateVerifier sha1
          (some (shaPassHash sha1 userUpper passUpper))
          (hexOrZero saltHex)))) = true := by
  simp [passwordMatchesVerifier, hexOrZero_some_toHexNibbles]

/-- EXC-SRP-5 with EXC-SRP-2 (named, never closed): a garbage
(absent) salt hex checks the password against the salt-`0`
verifier rather than rejecting — observable only on
non-canonical rows, where C++ rejects outright. -/
theorem passwordMatchesVerifier_garbage_salt
    (sha1 : List Nat → List Nat) (userUpper passUpper : List Nat)
    (storedVHex : Option (List Nat)) :
    passwordMatchesVerifier sha1 userUpper passUpper none
        storedVHex =
      (calculateVerifier sha1
          (some (shaPassHash sha1 userUpper passUpper)) 0 ==
        hexOrZero storedVHex) := by
  simp [passwordMatchesVerifier, hexOrZero_none]

/-- EXC-SRP-5 (named, never closed): padding the stored
verifier hex with a leading zero nibble does not change the
check — the Rust integer compare, against C++'s exact-string
compare on non-canonical rows. -/
theorem passwordMatchesVerifier_padded_stored
    (sha1 : List Nat → List Nat) (userUpper passUpper : List Nat)
    (saltHex : Option (List Nat)) (stored : List Nat) :
    passwordMatchesVerifier sha1 userUpper passUpper saltHex
        (some (0 :: stored)) =
      passwordMatchesVerifier sha1 userUpper passUpper saltHex
        (some stored) := by
  simp [passwordMatchesVerifier, hexOrZero_cons_zero]

/-! ## Ephemeral and the broken-row gate -/

/-- P-SRP-8: the host public ephemeral is `(3v + g^b) mod N`. -/
theorem hostPublicB_eq (v b : Nat) :
    hostPublicB v b =
      (v * 3 + modPow generatorG b primeN) % primeN := rfl

/-- P-SRP-8: every host public ephemeral is reduced below
`N`. -/
theorem hostPublicB_lt (v b : Nat) : hostPublicB v b < primeN := by
  unfold hostPublicB
  exact Nat.mod_lt _ (by decide)

/-- P-SRP-8: `B ≡ 3v + g^b (mod N)` — the congruence the
client's `(B - 3v)` base reduction (and so session-key
agreement) rests on. -/
theorem hostPublicB_modEq (v b : Nat) :
    hostPublicB v b ≡ v * 3 + generatorG ^ b [MOD primeN] := by
  rw [hostPublicB_eq]
  exact (Nat.mod_modEq _ _).trans
    (Nat.ModEq.add_left _ (modPow_modEq_pow (by decide)))

/-- Session setup fields: injected `b` and `B`, stored `v`/`s`,
`A` zero until presented, `K`/`M` zero-filled. -/
theorem hostEphemeralWithB_fields (v s b : Nat) :
    (hostEphemeralWithB v s b).b = b ∧
      (hostEphemeralWithB v s b).publicB = hostPublicB v b ∧
      (hostEphemeralWithB v s b).v = v ∧
      (hostEphemeralWithB v s b).s = s ∧
      (hostEphemeralWithB v s b).a = 0 ∧
      (hostEphemeralWithB v s b).k = List.replicate 40 0 ∧
      (hostEphemeralWithB v s b).m = List.replicate 20 0 := by
  simp [hostEphemeralWithB]

/-- P-SRP-8/EXC-SRP-6: the fresh private ephemeral is the
forced value of the 19 random bytes (named, never closed). -/
theorem hostEphemeral_b (v s : Nat) (rand19 : List Nat) :
    (hostEphemeral v s rand19).b = forcedRandomValue rand19 := rfl

/-- P-SRP-8: the fresh public ephemeral is `B` at that forced
private value. -/
theorem hostEphemeral_publicB (v s : Nat) (rand19 : List Nat) :
    (hostEphemeral v s rand19).publicB =
      hostPublicB v (forcedRandomValue rand19) := rfl

/-- P-SRP-2/P-SRP-8: `B` on the wire decodes back to `B`. -/
theorem publicBBytes32_roundtrip (sess : Session) :
    fromBytesLe (publicBBytes32 sess) = sess.publicB :=
  fromBytesLe_toBytesLePadded _ _

/-- P-SRP-2/P-SRP-8: `B` on the wire is the 32-minimum padded
length for its value. -/
theorem publicBBytes32_length (sess : Session) :
    (publicBBytes32 sess).length =
      max 32 (toBytesLe sess.publicB).length :=
  toBytesLePadded_length _ _

/-- The salt on the wire is the minimal encoding, never
padded. -/
theorem saltWireBytes_eq (sess : Session) :
    saltWireBytes sess = toBytesLe sess.s := rfl

/-- The salt on the wire decodes back to the salt. -/
theorem saltWireBytes_roundtrip (sess : Session) :
    fromBytesLe (saltWireBytes sess) = sess.s :=
  fromBytesLe_toBytesLe _

/-- P-SRP-23: the broken-row gate passes exactly when both
database values parse nonzero. -/
theorem dbGate_eq_some_iff (vHex sHex : Option (List Nat))
    (v s : Nat) :
    dbGate vHex sHex = some (v, s) ↔
      parseNonzeroHex vHex = some v ∧
        parseNonzeroHex sHex = some s := by
  unfold dbGate
  cases parseNonzeroHex vHex <;> cases parseNonzeroHex sHex <;>
    simp

/-- P-SRP-23: the broken-row gate fails exactly when either
database value fails its parse-nonzero check. -/
theorem dbGate_eq_none_iff (vHex sHex : Option (List Nat)) :
    dbGate vHex sHex = none ↔
      parseNonzeroHex vHex = none ∨
        parseNonzeroHex sHex = none := by
  unfold dbGate
  cases parseNonzeroHex vHex <;> cases parseNonzeroHex sHex <;>
    simp

/-- P-SRP-23: values past the gate are both nonzero, so the
EXC-SRP-2 compute-through arms never bite on the logon
path. -/
theorem dbGate_some_nonzero {vHex sHex : Option (List Nat)}
    {v s : Nat} (h : dbGate vHex sHex = some (v, s)) :
    v ≠ 0 ∧ s ≠ 0 := by
  obtain ⟨hv, hs⟩ := (dbGate_eq_some_iff vHex sHex v s).mp h
  exact ⟨(parseNonzeroHex_eq_some_iff vHex v).mp hv |>.2,
    (parseNonzeroHex_eq_some_iff sHex s).mp hs |>.2⟩

/-- P-SRP-23 rejection edge: an unparseable verifier hex closes
the gate (handler replies `wowFailFailNoaccess`). -/
theorem dbGate_rejects_unparseable_v {vHex : Option (List Nat)}
    (sHex : Option (List Nat)) (h : parseHex vHex = none) :
    dbGate vHex sHex = none := by
  have h0 : parseNonzeroHex vHex = none :=
    (parseNonzeroHex_eq_none_iff vHex).mpr (Or.inl h)
  exact (dbGate_eq_none_iff vHex sHex).mpr (Or.inl h0)

/-- P-SRP-23 rejection edge: a zero verifier closes the
gate. -/
theorem dbGate_rejects_zero_v {vHex : Option (List Nat)}
    (sHex : Option (List Nat)) (h : parseHex vHex = some 0) :
    dbGate vHex sHex = none := by
  have h0 : parseNonzeroHex vHex = none :=
    (parseNonzeroHex_eq_none_iff vHex).mpr (Or.inr h)
  exact (dbGate_eq_none_iff vHex sHex).mpr (Or.inl h0)

/-- P-SRP-23 rejection edge: an unparseable salt hex closes the
gate (handler replies `wowFailFailNoaccess`). -/
theorem dbGate_rejects_unparseable_s (vHex : Option (List Nat))
    {sHex : Option (List Nat)} (h : parseHex sHex = none) :
    dbGate vHex sHex = none := by
  have h0 : parseNonzeroHex sHex = none :=
    (parseNonzeroHex_eq_none_iff sHex).mpr (Or.inl h)
  exact (dbGate_eq_none_iff vHex sHex).mpr (Or.inr h0)

/-- P-SRP-23 rejection edge: a zero salt closes the gate. -/
theorem dbGate_rejects_zero_s (vHex : Option (List Nat))
    {sHex : Option (List Nat)} (h : parseHex sHex = some 0) :
    dbGate vHex sHex = none := by
  have h0 : parseNonzeroHex sHex = none :=
    (parseNonzeroHex_eq_none_iff sHex).mpr (Or.inr h)
  exact (dbGate_eq_none_iff vHex sHex).mpr (Or.inr h0)

/-- A challenge-stage failure is `[command, 0, error]`. -/
theorem challengeFailure_eq (e : Nat) :
    challengeFailure e = [cmdLogonChallenge, 0, e % 256] := rfl

/-- A challenge-stage failure is three bytes (contrast the
two-byte proof-stage `logonFailure`). -/
theorem challengeFailure_length (e : Nat) :
    (challengeFailure e).length = 3 := rfl

/-- P-SRP-23: the broken-row reply bytes, pinned. -/
theorem challengeFailure_noaccess_pin :
    challengeFailure wowFailFailNoaccess = [0, 0, 13] := by decide

/-- P-SRP-19: the shared challenge-response head layout is as
the builder writes it (used by the three arm equations). -/
theorem logonChallengeSuccess_some (bBytes32 gBytes nBytes32
    sBytes grid pinSalt : List Nat) (build : Nat) :
    logonChallengeSuccess bBytes32 gBytes nBytes32 sBytes build
        (some (grid, pinSalt)) =
      ([cmdLogonChallenge, 0, wowSuccess] ++ bBytes32 ++ [1] ++
        gBytes ++ [32] ++ nBytes32 ++ sBytes ++
        versionChallenge) ++ [1] ++ grid ++ pinSalt := rfl

/-- P-SRP-19: without PIN, builds from 5428 get the single zero
tail byte. -/
theorem logonChallengeSuccess_none_ge (bBytes32 gBytes nBytes32
    sBytes : List Nat) {build : Nat} (h : build ≥ 5428) :
    logonChallengeSuccess bBytes32 gBytes nBytes32 sBytes build
        none =
      ([cmdLogonChallenge, 0, wowSuccess] ++ bBytes32 ++ [1] ++
        gBytes ++ [32] ++ nBytes32 ++ sBytes ++
        versionChallenge) ++ [0] := by
  simp [logonChallengeSuccess, h]

/-- P-SRP-19: without PIN, older builds get no tail byte. -/
theorem logonChallengeSuccess_none_lt (bBytes32 gBytes nBytes32
    sBytes : List Nat) {build : Nat} (h : build < 5428) :
    logonChallengeSuccess bBytes32 gBytes nBytes32 sBytes build
        none =
      [cmdLogonChallenge, 0, wowSuccess] ++ bBytes32 ++ [1] ++
        gBytes ++ [32] ++ nBytes32 ++ sBytes ++
        versionChallenge := by
  have hnot : ¬build ≥ 5428 := by omega
  simp [logonChallengeSuccess, hnot]

/-- P-SRP-19: response length without PIN on a modern build is
the fixed framing (22 bytes) plus the variable fields. -/
theorem logonChallengeSuccess_length_none_ge (bBytes32 gBytes
    nBytes32 sBytes : List Nat) {build : Nat} (h : build ≥ 5428) :
    (logonChallengeSuccess bBytes32 gBytes nBytes32 sBytes build
        none).length =
      22 + bBytes32.length + gBytes.length + nBytes32.length +
        sBytes.length := by
  rw [logonChallengeSuccess_none_ge _ _ _ _ h]
  simp only [List.length_append, List.length_cons, List.length_nil,
    versionChallenge_length]
  omega

/-- P-SRP-19: response length with the PIN tail is the fixed
framing plus the variable fields and both PIN parts. -/
theorem logonChallengeSuccess_length_some (bBytes32 gBytes
    nBytes32 sBytes grid pinSalt : List Nat) (build : Nat) :
    (logonChallengeSuccess bBytes32 gBytes nBytes32 sBytes build
        (some (grid, pinSalt))).length =
      22 + bBytes32.length + gBytes.length + nBytes32.length +
        sBytes.length + grid.length + pinSalt.length := by
  rw [logonChallengeSuccess_some]
  simp only [List.length_append, List.length_cons, List.length_nil,
    versionChallenge_length]
  omega

/-! ## SessionKey: the `A` guard and session-key agreement -/

/-- P-SRP-10: acceptance is exactly nonzero and not a multiple
of `N`. -/
theorem aAccepted_iff (a : Nat) :
    aAccepted a = true ↔ a ≠ 0 ∧ a % primeN ≠ 0 := by
  simp [aAccepted]

/-- P-SRP-10: the first guard test is subsumed by the second
(the modeled shape keeps both, as both implementations write
them). -/
theorem aAccepted_eq_mod_ne (a : Nat) :
    aAccepted a = (a % primeN != 0) := by
  by_cases hmod : a % primeN = 0
  · simp [aAccepted, hmod]
  · have ha : a ≠ 0 := fun h => hmod (by rw [h]; exact Nat.zero_mod _)
    simp [aAccepted, ha, hmod]

/-- P-SRP-10 rejection edge: `A = 0` is rejected. -/
theorem aAccepted_zero : aAccepted 0 = false := by
  simp [aAccepted]

/-- P-SRP-10 rejection edge: `A = N` is rejected. -/
theorem aAccepted_primeN : aAccepted primeN = false := by
  simp [aAccepted, Nat.mod_self]

/-- P-SRP-10 rejection edge: every multiple of `N` is
rejected. -/
theorem aAccepted_mul_primeN (k : Nat) :
    aAccepted (k * primeN) = false := by
  simp [aAccepted]

/-- P-SRP-10: values strictly between `0` and `N` are
accepted. -/
theorem aAccepted_of_pos_lt {a : Nat} (hpos : 0 < a)
    (hlt : a < primeN) : aAccepted a = true := by
  rw [aAccepted_eq_mod_ne, Nat.mod_eq_of_lt hlt]
  simp [show a ≠ 0 by omega]

/-- The client fixture in reduced form: `A = g^a % N`. -/
theorem clientPublicA_eq_pow_mod (a : Nat) :
    clientPublicA a = generatorG ^ a % primeN := by
  unfold clientPublicA
  exact modPow_eq_pow_mod (by decide)

/-- P-SRP-10: an honest client ephemeral `A = g^a mod N` is
always accepted — `g` is coprime to `N`, so no power of it is
`0 mod N`. -/
theorem aAccepted_clientPublicA (a : Nat) :
    aAccepted (clientPublicA a) = true := by
  have hN : primeN ≠ 0 := by decide
  have hcop : Nat.Coprime primeN (7 ^ a) := by
    have h7 : Nat.Coprime primeN 7 := by decide
    exact Nat.Coprime.pow_right a h7
  have hne : 7 ^ a % primeN ≠ 0 := by
    intro hz
    have hdvd : primeN ∣ 7 ^ a := Nat.dvd_of_mod_eq_zero hz
    have h1 : primeN = 1 := Nat.Coprime.eq_one_of_dvd hcop hdvd
    have hne1 : primeN ≠ 1 := by decide
    exact hne1 h1
  have hmp : clientPublicA a = 7 ^ a % primeN := by
    change modPow generatorG a primeN = 7 ^ a % primeN
    have hgen : generatorG = 7 := rfl
    rw [hgen]
    exact modPow_eq_pow_mod hN
  rw [aAccepted_eq_mod_ne, hmp, Nat.mod_mod]
  simp [hne]

/-- P-SRP-11: the scrambling parameter hashes the two public
ephemeral feeds in order `A`, then `B`. -/
theorem scramblerU_eq (sha1 : List Nat → List Nat) (a publicB : Nat) :
    scramblerU sha1 a publicB =
      fromBytesLe (sha1 (feed a ++ feed publicB)) := by
  simp [scramblerU, sha1Of]

/-- P-SRP-12: the session value in power form
`S = (A * v^u) ^ b % N`, with Rust's explicit inner reduction
absorbed. -/
theorem sessionValueS_eq_pow_mod (a v u b : Nat) :
    sessionValueS a v u b = (a * v ^ u) ^ b % primeN := by
  unfold sessionValueS
  have hN : primeN ≠ 0 := by decide
  rw [modPow_eq_pow_mod hN, modPow_eq_pow_mod hN]
  have h1 : (a * (v ^ u % primeN)) % primeN ≡ a * v ^ u
      [MOD primeN] :=
    (Nat.mod_modEq _ _).trans
      (Nat.ModEq.mul (Nat.ModEq.refl a) (Nat.mod_modEq _ _))
  have h2 := Nat.ModEq.pow b h1
  exact h2

/-- P-SRP-12: every session value is reduced below `N`. -/
theorem sessionValueS_lt (a v u b : Nat) :
    sessionValueS a v u b < primeN := by
  unfold sessionValueS
  exact modPow_lt (by decide)

/-- The client fixture session value in power form. -/
theorem clientSessionValueS_eq_pow_mod (b a u x : Nat) :
    clientSessionValueS b a u x =
      (generatorG ^ b % primeN) ^ (a + u * x) % primeN := by
  unfold clientSessionValueS
  rw [modPow_eq_pow_mod (by decide),
    modPow_eq_pow_mod (by decide)]

/-- Session-key agreement (core): with verifier `v = g^x mod N`
and client ephemeral `A = g^a mod N`, the server's session value
equals the client's, for every scrambling value `u` and server
secret `b` — both are `g ^ (b * (a + u*x)) mod N`. -/
theorem session_agreement_core (x a b u : Nat) :
    sessionValueS (clientPublicA a)
        (modPow generatorG x primeN) u b =
      clientSessionValueS b a u x := by
  have hN : primeN ≠ 0 := by decide
  rw [sessionValueS_eq_pow_mod, clientPublicA_eq_pow_mod,
    clientSessionValueS_eq_pow_mod,
    modPow_eq_pow_mod hN]
  have hL : ((generatorG ^ a % primeN) *
        (generatorG ^ x % primeN) ^ u) ^ b
      ≡ generatorG ^ (b * (a + u * x)) [MOD primeN] := by
    have e1 : (generatorG ^ a % primeN) *
          (generatorG ^ x % primeN) ^ u
        ≡ generatorG ^ (a + u * x) [MOD primeN] := by
      have m1 := Nat.ModEq.mul (Nat.mod_modEq (generatorG ^ a) primeN)
        (Nat.ModEq.pow u (Nat.mod_modEq (generatorG ^ x) primeN))
      apply m1.trans
      have hexp : generatorG ^ a * (generatorG ^ x) ^ u =
          generatorG ^ (a + u * x) := by
        rw [← pow_mul, ← pow_add, mul_comm x u]
      rw [hexp]
    calc ((generatorG ^ a % primeN) *
          (generatorG ^ x % primeN) ^ u) ^ b
        ≡ (generatorG ^ (a + u * x)) ^ b [MOD primeN] :=
          Nat.ModEq.pow b e1
      _ = generatorG ^ (b * (a + u * x)) := by
          rw [← pow_mul]; ring_nf
  have hR : (generatorG ^ b % primeN) ^ (a + u * x)
      ≡ generatorG ^ (b * (a + u * x)) [MOD primeN] := by
    calc (generatorG ^ b % primeN) ^ (a + u * x)
        ≡ (generatorG ^ b) ^ (a + u * x) [MOD primeN] :=
          Nat.ModEq.pow _ (Nat.mod_modEq _ _)
      _ = generatorG ^ (b * (a + u * x)) := by rw [← pow_mul]
  exact hL.trans hR.symm

/-- Session-key agreement: both sides derive the same strong
key `K` from their equal session values, for every oracle
`sha1`. -/
theorem session_key_agreement (sha1 : List Nat → List Nat)
    (x a b u : Nat) :
    hashSessionKey sha1
        (sessionValueS (clientPublicA a)
          (modPow generatorG x primeN) u b) =
      hashSessionKey sha1 (clientSessionValueS b a u x) :=
  congrArg (hashSessionKey sha1) (session_agreement_core x a b u)

/-- Agreement instantiated at the password verifier: with
`v` built by `calculateVerifier` from identity hex and salt,
and `u` the modeled scrambler at `B = hostPublicB v b`, the
server session value is the client's at exponent
`verifierX salt identity`. -/
theorem verifier_session_agreement (sha1 : List Nat → List Nat)
    (salt identity a b : Nat) :
    sessionValueS (clientPublicA a)
        (calculateVerifier sha1 (some (toHexNibbles identity))
          salt)
        (scramblerU sha1 (clientPublicA a)
          (hostPublicB
            (calculateVerifier sha1 (some (toHexNibbles identity))
              salt) b)) b =
      clientSessionValueS b a
        (scramblerU sha1 (clientPublicA a)
          (hostPublicB
            (calculateVerifier sha1 (some (toHexNibbles identity))
              salt) b))
        (verifierX sha1 salt identity) := by
  rw [calculateVerifier_some_toHexNibbles]
  exact session_agreement_core _ _ _ _

/-- Verifier-instantiated agreement at the key: both sides
derive the same `K`. -/
theorem verifier_session_key_agreement (sha1 : List Nat → List Nat)
    (salt identity a b : Nat) :
    hashSessionKey sha1
        (sessionValueS (clientPublicA a)
          (calculateVerifier sha1 (some (toHexNibbles identity))
            salt)
          (scramblerU sha1 (clientPublicA a)
            (hostPublicB
              (calculateVerifier sha1
                (some (toHexNibbles identity)) salt) b)) b) =
      hashSessionKey sha1
        (clientSessionValueS b a
          (scramblerU sha1 (clientPublicA a)
            (hostPublicB
              (calculateVerifier sha1
                (some (toHexNibbles identity)) salt) b))
          (verifierX sha1 salt identity)) :=
  congrArg (hashSessionKey sha1)
    (verifier_session_agreement sha1 salt identity a b)

/-- P-SRP-13: the interleaved strong key is always 40 bytes,
whatever the oracle returns. -/
theorem hashSessionKey_length (sha1 : List Nat → List Nat)
    (sVal : Nat) : (hashSessionKey sha1 sVal).length = 40 := by
  unfold hashSessionKey
  simp [List.length_flatMap]

/-- P-SRP-10 rejection edge, at the session-key step: a
degenerate presented `A` is stored but derives nothing — `K`
is untouched and the verdict is `false` (order faithful on both
sides; the observable close-vs-hang difference is EXC-SRP-3 at
the handler arm). -/
theorem calculateSessionKey_rejected (sha1 : List Nat → List Nat)
    (sess : Session) (aBytes : List Nat)
    (h : aAccepted (fromBytesLe aBytes) = false) :
    calculateSessionKey sha1 sess aBytes =
      ({ sess with a := fromBytesLe aBytes }, false) := by
  simp [calculateSessionKey, h]

/-- Rejection leaves the previously stored key untouched. -/
theorem calculateSessionKey_rejected_k (sha1 : List Nat → List Nat)
    (sess : Session) (aBytes : List Nat)
    (h : aAccepted (fromBytesLe aBytes) = false) :
    (calculateSessionKey sha1 sess aBytes).1.k = sess.k := by
  rw [calculateSessionKey_rejected _ _ _ h]

/-- P-SRP-11..13 accepted arm: `A` is stored and `K` is the
interleave hash of the session value at the modeled
scrambler. -/
theorem calculateSessionKey_accepted (sha1 : List Nat → List Nat)
    (sess : Session) (aBytes : List Nat)
    (h : aAccepted (fromBytesLe aBytes) = true) :
    calculateSessionKey sha1 sess aBytes =
      ({ { sess with a := fromBytesLe aBytes } with
          k := hashSessionKey sha1
            (sessionValueS (fromBytesLe aBytes) sess.v
              (scramblerU sha1 (fromBytesLe aBytes) sess.publicB)
              sess.b) },
        true) := by
  simp [calculateSessionKey, h]

/-- The accepted arm changes only `A` and `K`; every other
session field is preserved. -/
theorem calculateSessionKey_accepted_fields
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes : List Nat)
    (h : aAccepted (fromBytesLe aBytes) = true) :
    (calculateSessionKey sha1 sess aBytes).1.b = sess.b ∧
      (calculateSessionKey sha1 sess aBytes).1.publicB =
        sess.publicB ∧
      (calculateSessionKey sha1 sess aBytes).1.v = sess.v ∧
      (calculateSessionKey sha1 sess aBytes).1.s = sess.s ∧
      (calculateSessionKey sha1 sess aBytes).1.m = sess.m ∧
      (calculateSessionKey sha1 sess aBytes).1.a =
        fromBytesLe aBytes := by
  rw [calculateSessionKey_accepted _ _ _ h]
  simp

/-- End-to-end agreement through the modeled session-key step:
a session built for verifier `g^x` with server secret `b`,
presented wire bytes decoding to the honest `A = g^a mod N`,
accepts and stores exactly the client-derived `K`. -/
theorem calculateSessionKey_client_agreement
    (sha1 : List Nat → List Nat) (x a b s : Nat)
    (aBytes : List Nat)
    (hbytes : fromBytesLe aBytes = clientPublicA a) :
    (calculateSessionKey sha1
        (hostEphemeralWithB (modPow generatorG x primeN) s b)
        aBytes).2 = true ∧
      (calculateSessionKey sha1
          (hostEphemeralWithB (modPow generatorG x primeN) s b)
          aBytes).1.k =
        hashSessionKey sha1
          (clientSessionValueS b a
            (scramblerU sha1 (clientPublicA a)
              (hostPublicB (modPow generatorG x primeN) b)) x) := by
  have ha : aAccepted (fromBytesLe aBytes) = true := by
    rw [hbytes]
    exact aAccepted_clientPublicA a
  rw [calculateSessionKey_accepted _ _ _ ha]
  refine ⟨rfl, ?_⟩
  change hashSessionKey sha1
      (sessionValueS (fromBytesLe aBytes)
        (modPow generatorG x primeN)
        (scramblerU sha1 (fromBytesLe aBytes)
          (hostPublicB (modPow generatorG x primeN) b)) b) =
    hashSessionKey sha1
      (clientSessionValueS b a
        (scramblerU sha1 (clientPublicA a)
          (hostPublicB (modPow generatorG x primeN) b)) x)
  rw [hbytes]
  exact congrArg (hashSessionKey sha1)
    (session_agreement_core x a b _)

/-- End-to-end agreement with `A` sent as its minimal
encoding. -/
theorem calculateSessionKey_client_agreement_minimal
    (sha1 : List Nat → List Nat) (x a b s : Nat) :
    (calculateSessionKey sha1
        (hostEphemeralWithB (modPow generatorG x primeN) s b)
        (toBytesLe (clientPublicA a))).2 = true ∧
      (calculateSessionKey sha1
          (hostEphemeralWithB (modPow generatorG x primeN) s b)
          (toBytesLe (clientPublicA a))).1.k =
        hashSessionKey sha1
          (clientSessionValueS b a
            (scramblerU sha1 (clientPublicA a)
              (hostPublicB (modPow generatorG x primeN) b)) x) :=
  calculateSessionKey_client_agreement sha1 x a b s _
    (fromBytesLe_toBytesLe _)

/-- End-to-end agreement with `A` sent in its 32-byte padded
wire form: padding decodes away, same key. -/
theorem calculateSessionKey_client_agreement_padded32
    (sha1 : List Nat → List Nat) (x a b s : Nat) :
    (calculateSessionKey sha1
        (hostEphemeralWithB (modPow generatorG x primeN) s b)
        (toBytesLePadded (clientPublicA a) 32)).2 = true ∧
      (calculateSessionKey sha1
          (hostEphemeralWithB (modPow generatorG x primeN) s b)
          (toBytesLePadded (clientPublicA a) 32)).1.k =
        hashSessionKey sha1
          (clientSessionValueS b a
            (scramblerU sha1 (clientPublicA a)
              (hostPublicB (modPow generatorG x primeN) b)) x) :=
  calculateSessionKey_client_agreement sha1 x a b s _
    (fromBytesLe_toBytesLePadded _ _)

/-! ## Proofs and proof-stage packets -/

/-- P-SRP-14: the proof constant `t3` is the xor of the two
constant hashes, read little-endian. -/
theorem proofT3_eq (sha1 : List Nat → List Nat) :
    proofT3 sha1 =
      fromBytesLe
        (xorBytes (sha1 (feed primeN)) (sha1 (feed generatorG))) :=
  rfl

/-- P-SRP-14: the expected client proof hashes its six parts in
written order, with the username exactly as sent and `K` fed
through the integer round trip (the shared trailing-zero
knife-edge, not a divergence). -/
theorem expectedProofM_eq (sha1 : List Nat → List Nat)
    (username : List Nat) (sess : Session) :
    expectedProofM sha1 username sess =
      sha1 (feed (proofT3 sha1) ++ sha1 username ++ feed sess.s ++
        feed sess.a ++ feed sess.publicB ++
        feed (fromBytesLe sess.k)) := by
  simp [expectedProofM, sha1Of]

/-- Storing the expected proof writes exactly that proof into
`M`. -/
theorem calculateProof_m (sha1 : List Nat → List Nat)
    (sess : Session) (username : List Nat) :
    (calculateProof sha1 sess username).m =
      expectedProofM sha1 username sess := rfl

/-- Storing the expected proof changes no other session
field. -/
theorem calculateProof_fields (sha1 : List Nat → List Nat)
    (sess : Session) (username : List Nat) :
    (calculateProof sha1 sess username).b = sess.b ∧
      (calculateProof sha1 sess username).publicB = sess.publicB ∧
      (calculateProof sha1 sess username).v = sess.v ∧
      (calculateProof sha1 sess username).s = sess.s ∧
      (calculateProof sha1 sess username).a = sess.a ∧
      (calculateProof sha1 sess username).k = sess.k := by
  simp [calculateProof]

/-- P-SRP-15: the proof check is true exactly on byte equality
with the stored `M` (the Rust true-on-match reading; the C++
false-on-match characterization is observable-identical, see
the model). -/
theorem proofMatches_iff (sess : Session) (clientM1 : List Nat) :
    proofMatches sess clientM1 = true ↔ sess.m = clientM1 := by
  simp [proofMatches]

/-- P-SRP-15: presenting the computed proof itself matches. -/
theorem proofMatches_self (sess : Session) :
    proofMatches sess sess.m = true := by
  simp [proofMatches]

/-- P-SRP-15 rejection substrate: any other byte list
fails. -/
theorem proofMatches_false_of_ne {sess : Session}
    {clientM1 : List Nat} (h : sess.m ≠ clientM1) :
    proofMatches sess clientM1 = false := by
  simp [proofMatches, h]

/-- After proof computation, the check is byte equality with
the expected proof of the pre-proof session. -/
theorem proofMatches_calculateProof (sha1 : List Nat → List Nat)
    (sess : Session) (username clientM1 : List Nat) :
    proofMatches (calculateProof sha1 sess username) clientM1 =
      (expectedProofM sha1 username sess == clientM1) := rfl

/-- P-SRP-16: the server proof hashes `A`, `M`, `K` feeds in
order, both digests through the integer round trip. -/
theorem serverProofM2_eq (sha1 : List Nat → List Nat)
    (sess : Session) :
    serverProofM2 sha1 sess =
      sha1 (feed sess.a ++ feed (fromBytesLe sess.m) ++
        feed (fromBytesLe sess.k)) := by
  simp [serverProofM2, sha1Of]

/-- P-SRP-13: the stored session key is the unpadded hex of the
little-endian `K` value. -/
theorem sessionKeyHex_eq (sess : Session) :
    sessionKeyHex sess = toHexNibbles (fromBytesLe sess.k) := rfl

/-- P-SRP-13: the stored hex parses back to exactly the key
value — world-side reading recovers `K`. -/
theorem sessionKeyHex_parse (sess : Session) :
    hexOrZero (some (sessionKeyHex sess)) = fromBytesLe sess.k :=
  hexOrZero_some_toHexNibbles _

/-- Wire widths of the little-endian integer writes. -/
theorem u32Le_u16Le_length (n : Nat) :
    (u32Le n).length = max 4 (toBytesLe n).length ∧
      (u16Le n).length = max 2 (toBytesLe n).length :=
  ⟨toBytesLePadded_length _ _, toBytesLePadded_length _ _⟩

/-- Wire pins: zero writes all-zero bytes, and the `PROPASS`
account flag is `[00 00 40 00]` little-endian. -/
theorem u32Le_u16Le_pins :
    u32Le 0 = [0, 0, 0, 0] ∧ u16Le 0 = [0, 0] ∧
      u32Le accountFlagPropass = [0, 0, 64, 0] := by decide

/-- A proof-stage bare status is `[command, result]`. -/
theorem logonFailure_eq (cmd e : Nat) :
    logonFailure cmd e = [cmd % 256, e % 256] := rfl

/-- Proof-stage statuses are two bytes (contrast
`challengeFailure`). -/
theorem logonFailure_length (cmd e : Nat) :
    (logonFailure cmd e).length = 2 := rfl

/-- The three bare statuses the handlers send, pinned as
bytes: version failure (logon), success (reconnect), and the
wrong-password base. -/
theorem logonFailure_pins :
    logonFailure cmdLogonProof wowFailVersionInvalid = [1, 9] ∧
      logonFailure cmdReconnectProof wowSuccess = [3, 0] ∧
      logonFailure cmdLogonProof wowFailUnknownAccount = [1, 4] := by
  decide

/-- P-SRP-20: below build 6299 the success reply carries only
the survey id after `M2`. -/
theorem logonProofSuccess_lt_6299 {build : Nat} (h : build < 6299)
    (m2 : List Nat) :
    logonProofSuccess build m2 =
      ([cmdLogonProof, 0] ++ m2) ++ u32Le 0 := by
  simp [logonProofSuccess, h]

/-- P-SRP-20: from build 6299 the login flags join. -/
theorem logonProofSuccess_mid {build : Nat} (h1 : 6299 ≤ build)
    (h2 : build < 8089) (m2 : List Nat) :
    logonProofSuccess build m2 =
      ([cmdLogonProof, 0] ++ m2) ++ u32Le 0 ++ u16Le 0 := by
  have hn1 : ¬build < 6299 := by omega
  simp [logonProofSuccess, hn1, h2]

/-- P-SRP-20: from build 8089 the `PROPASS` account flags lead
the trailer. -/
theorem logonProofSuccess_ge_8089 {build : Nat} (h : 8089 ≤ build)
    (m2 : List Nat) :
    logonProofSuccess build m2 =
      ([cmdLogonProof, 0] ++ m2) ++ u32Le accountFlagPropass ++
        u32Le 0 ++ u16Le 0 := by
  have hn1 : ¬build < 6299 := by omega
  have hn2 : ¬build < 8089 := by omega
  simp [logonProofSuccess, hn1, hn2]

/-- P-SRP-20: build 5875 (the 1.12.1 client) always takes the
first form, pinned end to end. -/
theorem logonProofSuccess_build5875_pin (m2 : List Nat) :
    logonProofSuccess 5875 m2 =
      [cmdLogonProof, 0] ++ m2 ++ [0, 0, 0, 0] := by
  rw [logonProofSuccess_lt_6299 (by norm_num)]
  rw [u32Le_u16Le_pins.1]

/-- P-SRP-21: past build 6005 the wrong-password reply gains
two zero bytes. -/
theorem wrongPasswordReply_of_gt {build : Nat} (h : build > 6005) :
    wrongPasswordReply build =
      logonFailure cmdLogonProof wowFailUnknownAccount ++
        [0, 0] := by
  simp [wrongPasswordReply, h]

/-- P-SRP-21: at or below build 6005 it is the bare two-byte
status. -/
theorem wrongPasswordReply_of_le {build : Nat} (h : build ≤ 6005) :
    wrongPasswordReply build =
      logonFailure cmdLogonProof wowFailUnknownAccount := by
  have hnot : ¬build > 6005 := by omega
  simp [wrongPasswordReply, hnot]

/-- P-SRP-21: boundary pins at the 1.12.1 build and around the
6005 cutoff. -/
theorem wrongPasswordReply_pins :
    wrongPasswordReply 5875 = [1, 4] ∧
      wrongPasswordReply 6005 = [1, 4] ∧
      wrongPasswordReply 6006 = [1, 4, 0, 0] := by decide

/-! ## The logon proof step: every arm in handler order -/

/-- EXC-SRP-3 (named here, never closed): on degenerate `A`
the modeled Rust arm closes with no reply, whatever the proof,
PIN, and version inputs are — the first check in the handler.
C++ hangs instead; neither side sends a byte. -/
theorem logonProofStep_rejectA (sha1 : List Nat → List Nat)
    (sess : Session) (aBytes username clientM1 : List Nat)
    (pinOk versionOk : Bool) (build : Nat)
    (h : aAccepted (fromBytesLe aBytes) = false) :
    logonProofStep sha1 sess aBytes username clientM1 pinOk
        versionOk build =
      (LogonProofOutcome.closeRejectA,
        { sess with a := fromBytesLe aBytes }) := by
  simp [logonProofStep,
    calculateSessionKey_rejected sha1 sess aBytes h]

/-- Rejection edge: an accepted `A` with a mismatched client
proof gets the wrong-password reply, whatever the version
verdict is (proof is checked before version). -/
theorem logonProofStep_wrongPassword_of_mismatch
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat)
    (pinOk versionOk : Bool) (build : Nat)
    (ha : aAccepted (fromBytesLe aBytes) = true)
    (hm : expectedProofM sha1 username
        (calculateSessionKey sha1 sess aBytes).1 ≠ clientM1) :
    logonProofStep sha1 sess aBytes username clientM1 pinOk
        versionOk build =
      (LogonProofOutcome.wrongPassword (wrongPasswordReply build),
        calculateProof sha1
          (calculateSessionKey sha1 sess aBytes).1 username) := by
  have hcalc := calculateSessionKey_accepted sha1 sess aBytes ha
  have hpm : proofMatches
      (calculateProof sha1
        (calculateSessionKey sha1 sess aBytes).1 username)
      clientM1 = false := by
    simp [proofMatches, calculateProof, hm]
  simp only [hcalc] at hpm
  simp [logonProofStep, hcalc, hpm]

/-- Ordering pin: proof mismatch beats version failure — with
both wrong, the reply is the wrong-password reply, not the
version reply. -/
theorem logonProofStep_mismatch_precedes_version
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat) (pinOk : Bool)
    (build : Nat)
    (ha : aAccepted (fromBytesLe aBytes) = true)
    (hm : expectedProofM sha1 username
        (calculateSessionKey sha1 sess aBytes).1 ≠ clientM1) :
    logonProofStep sha1 sess aBytes username clientM1 pinOk
        false build =
      (LogonProofOutcome.wrongPassword (wrongPasswordReply build),
        calculateProof sha1
          (calculateSessionKey sha1 sess aBytes).1 username) :=
  logonProofStep_wrongPassword_of_mismatch sha1 sess aBytes
    username clientM1 pinOk false build ha hm

/-- Rejection edge: a failed PIN verdict gets the
wrong-password reply even when the proof itself matches (the
PIN body is outside the seam; its verdict is the input). -/
theorem logonProofStep_wrongPassword_of_pin_fail
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat) (versionOk : Bool)
    (build : Nat)
    (ha : aAccepted (fromBytesLe aBytes) = true) :
    logonProofStep sha1 sess aBytes username clientM1 false
        versionOk build =
      (LogonProofOutcome.wrongPassword (wrongPasswordReply build),
        calculateProof sha1
          (calculateSessionKey sha1 sess aBytes).1 username) := by
  have hcalc := calculateSessionKey_accepted sha1 sess aBytes ha
  simp [logonProofStep, hcalc]

/-- Rejection edge (P-SRP-22 arm): a good proof and PIN with a
failed version verdict gets the `[1, 9]` version reply. -/
theorem logonProofStep_versionInvalid
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat) (build : Nat)
    (ha : aAccepted (fromBytesLe aBytes) = true)
    (hm : expectedProofM sha1 username
        (calculateSessionKey sha1 sess aBytes).1 = clientM1) :
    logonProofStep sha1 sess aBytes username clientM1 true
        false build =
      (LogonProofOutcome.versionInvalid [1, 9],
        calculateProof sha1
          (calculateSessionKey sha1 sess aBytes).1 username) := by
  have hcalc := calculateSessionKey_accepted sha1 sess aBytes ha
  have hpm : proofMatches
      (calculateProof sha1
        (calculateSessionKey sha1 sess aBytes).1 username)
      clientM1 = true := by
    simp [proofMatches, calculateProof, hm]
  simp only [hcalc] at hpm
  simp [logonProofStep, hcalc, hpm, logonFailure_pins.1]

/-- Success arm: accepted `A`, matching proof, PIN and version
verdicts good — authenticated with the build-shaped `M2` reply
and the stored key hex of the post-proof session. -/
theorem logonProofStep_authenticated
    (sha1 : List Nat → List Nat) (sess : Session)
    (aBytes username clientM1 : List Nat) (build : Nat)
    (ha : aAccepted (fromBytesLe aBytes) = true)
    (hm : expectedProofM sha1 username
        (calculateSessionKey sha1 sess aBytes).1 = clientM1) :
    logonProofStep sha1 sess aBytes username clientM1 true
        true build =
      (LogonProofOutcome.authenticated
          (logonProofSuccess build
            (serverProofM2 sha1
              (calculateProof sha1
                (calculateSessionKey sha1 sess aBytes).1
                username)))
          (sessionKeyHex
            (calculateProof sha1
              (calculateSessionKey sha1 sess aBytes).1 username)),
        calculateProof sha1
          (calculateSessionKey sha1 sess aBytes).1 username) := by
  have hcalc := calculateSessionKey_accepted sha1 sess aBytes ha
  have hpm : proofMatches
      (calculateProof sha1
        (calculateSessionKey sha1 sess aBytes).1 username)
      clientM1 = true := by
    simp [proofMatches, calculateProof, hm]
  simp only [hcalc] at hpm
  simp [logonProofStep, hcalc, hpm]

/-- Both-sides authentication: an honest client `A` (wire
bytes decoding to `g^a mod N`) presenting the expected proof
for the derived session authenticates — agreement and the
handler arms composed. -/
theorem logonProofStep_honest_client_authenticates
    (sha1 : List Nat → List Nat) (x a b s : Nat)
    (aBytes username : List Nat) (build : Nat)
    (hbytes : fromBytesLe aBytes = clientPublicA a) :
    (logonProofStep sha1
        (hostEphemeralWithB (modPow generatorG x primeN) s b)
        aBytes username
        (expectedProofM sha1 username
          (calculateSessionKey sha1
            (hostEphemeralWithB (modPow generatorG x primeN) s b)
            aBytes).1)
        true true build).1 =
      LogonProofOutcome.authenticated
        (logonProofSuccess build
          (serverProofM2 sha1
            (calculateProof sha1
              (calculateSessionKey sha1
                (hostEphemeralWithB (modPow generatorG x primeN) s
                  b) aBytes).1 username)))
        (sessionKeyHex
          (calculateProof sha1
            (calculateSessionKey sha1
              (hostEphemeralWithB (modPow generatorG x primeN) s b)
              aBytes).1 username)) := by
  have ha : aAccepted (fromBytesLe aBytes) = true := by
    rw [hbytes]
    exact aAccepted_clientPublicA a
  rw [logonProofStep_authenticated sha1 _ aBytes username _
    build ha rfl]

/-! ## Reconnect -/

/-- P-SRP-17/EXC-SRP-6: the reconnect random value is the
forced-random substrate over its bytes (named, never
closed). -/
theorem randomBiguint_eq (randBytes : List Nat) :
    randomBiguint randBytes = forcedRandomValue randBytes := rfl

/-- P-SRP-17/EXC-SRP-6: a reconnect value from a nonempty
buffer is odd, as Rust forces it. -/
theorem randomBiguint_odd {randBytes : List Nat}
    (hne : randBytes ≠ []) : randomBiguint randBytes % 2 = 1 :=
  forcedRandomValue_odd hne

/-- P-SRP-17: the challenge retains exactly the drawn random
value. -/
theorem reconnectChallenge_fst (rand16 : List Nat) :
    (reconnectChallenge rand16).1 = randomBiguint rand16 := rfl

/-- P-SRP-17: the challenge wire packet is command, zero, the
16-byte padded value, then the version-challenge bytes. -/
theorem reconnectChallenge_snd (rand16 : List Nat) :
    (reconnectChallenge rand16).2 =
      [cmdReconnectChallenge, 0] ++
        toBytesLePadded (randomBiguint rand16) 16 ++
        versionChallenge := rfl

/-- P-SRP-17: the challenge packet length is the framing plus
the value's 16-minimum padded width. -/
theorem reconnectChallenge_snd_length (rand16 : List Nat) :
    (reconnectChallenge rand16).2.length =
      18 + max 16 (toBytesLe (randomBiguint rand16)).length := by
  rw [reconnectChallenge_snd]
  simp only [List.length_append, List.length_cons,
    List.length_nil, versionChallenge_length,
    toBytesLePadded_length]
  omega

/-- P-SRP-18: with no loaded session key the guard fails. -/
theorem reconnectGuard_none (login : List Nat) (proofValue : Nat) :
    reconnectGuard login proofValue none = false := rfl

/-- P-SRP-18: with a loaded key, the guard is exactly nonempty
login, nonzero server value, nonzero key. -/
theorem reconnectGuard_some_iff (login : List Nat)
    (proofValue key : Nat) :
    reconnectGuard login proofValue (some key) = true ↔
      login ≠ [] ∧ proofValue ≠ 0 ∧ key ≠ 0 := by
  simp [reconnectGuard, and_assoc]

/-- P-SRP-18 rejection edge: an empty login fails the
guard. -/
theorem reconnectGuard_rejects_empty_login (proofValue key : Nat) :
    reconnectGuard [] proofValue (some key) = false := by
  simp [reconnectGuard]

/-- P-SRP-18 rejection edge: a zero server value fails the
guard. -/
theorem reconnectGuard_rejects_zero_proof (login : List Nat)
    (key : Nat) :
    reconnectGuard login 0 (some key) = false := by
  simp [reconnectGuard]

/-- P-SRP-18 rejection edge: a zero loaded key fails the
guard. -/
theorem reconnectGuard_rejects_zero_key (login : List Nat)
    (proofValue : Nat) :
    reconnectGuard login proofValue (some 0) = false := by
  simp [reconnectGuard]

/-- P-SRP-18: reconnect verification is exactly digest
equality at the modeled part order. -/
theorem verifyReconnectProof_iff (sha1 : List Nat → List Nat)
    (login r1 : List Nat) (proofValue strongKey : Nat)
    (r2 : List Nat) :
    verifyReconnectProof sha1 login r1 proofValue strongKey r2 =
        true ↔
      sha1Of sha1 [login, feed (fromBytesLe r1), feed proofValue,
        feed strongKey] = r2 := by
  simp [verifyReconnectProof]

/-- P-SRP-18: the client's own computed `R2` verifies. -/
theorem verifyReconnectProof_self (sha1 : List Nat → List Nat)
    (login r1 : List Nat) (proofValue strongKey : Nat) :
    verifyReconnectProof sha1 login r1 proofValue strongKey
      (sha1Of sha1 [login, feed (fromBytesLe r1), feed proofValue,
        feed strongKey]) = true := by
  simp [verifyReconnectProof]

/-- P-SRP-18 rejection substrate: any other `R2` fails. -/
theorem verifyReconnectProof_false_of_ne
    (sha1 : List Nat → List Nat) (login r1 : List Nat)
    (proofValue strongKey : Nat) {r2 : List Nat}
    (h : sha1Of sha1 [login, feed (fromBytesLe r1),
        feed proofValue, feed strongKey] ≠ r2) :
    verifyReconnectProof sha1 login r1 proofValue strongKey r2 =
      false := by
  simp [verifyReconnectProof, h]

/-- Rejection edge: any guard failure closes with no reply,
whatever the digest and version inputs are — the first check
in the handler. -/
theorem reconnectProofStep_guard (sha1 : List Nat → List Nat)
    (login r1 r2 : List Nat) (proofValue : Nat)
    (strongKey : Option Nat) (versionOk : Bool)
    (h : reconnectGuard login proofValue strongKey = false) :
    reconnectProofStep sha1 login r1 r2 proofValue strongKey
        versionOk =
      ReconnectOutcome.closeGuard := by
  simp [reconnectProofStep, h]

/-- Rejection edge: a missing loaded key closes at the
guard. -/
theorem reconnectProofStep_guard_none (sha1 : List Nat → List Nat)
    (login r1 r2 : List Nat) (proofValue : Nat)
    (versionOk : Bool) :
    reconnectProofStep sha1 login r1 r2 proofValue none
        versionOk =
      ReconnectOutcome.closeGuard :=
  reconnectProofStep_guard sha1 login r1 r2 proofValue none
    versionOk (reconnectGuard_none login proofValue)

/-- Rejection edge: past the guard, a digest mismatch closes
with no reply, whatever the version verdict is (digest is
checked before version; this close is explicit on both sides,
not a divergence). -/
theorem reconnectProofStep_invalid (sha1 : List Nat → List Nat)
    (login r1 r2 : List Nat) (proofValue key : Nat)
    (versionOk : Bool)
    (hguard : reconnectGuard login proofValue (some key) = true)
    (hdigest : sha1Of sha1 [login, feed (fromBytesLe r1),
        feed proofValue, feed key] ≠ r2) :
    reconnectProofStep sha1 login r1 r2 proofValue (some key)
        versionOk =
      ReconnectOutcome.closeInvalid := by
  have hv : verifyReconnectProof sha1 login r1 proofValue key r2 =
      false :=
    verifyReconnectProof_false_of_ne sha1 login r1 proofValue key
      hdigest
  simp [reconnectProofStep, hguard, hv]

/-- Ordering pin: digest mismatch beats version failure —
with both wrong, the outcome is the digest close. -/
theorem reconnectProofStep_invalid_precedes_version
    (sha1 : List Nat → List Nat) (login r1 r2 : List Nat)
    (proofValue key : Nat)
    (hguard : reconnectGuard login proofValue (some key) = true)
    (hdigest : sha1Of sha1 [login, feed (fromBytesLe r1),
        feed proofValue, feed key] ≠ r2) :
    reconnectProofStep sha1 login r1 r2 proofValue (some key)
        false =
      ReconnectOutcome.closeInvalid :=
  reconnectProofStep_invalid sha1 login r1 r2 proofValue key false
    hguard hdigest

/-- EXC-SRP-4 (named here, never closed): past guard and
digest, a failed version verdict closes silently — the modeled
Rust arm. C++ builds the version packet, never sends it, and
hangs; neither side sends a byte. -/
theorem reconnectProofStep_version_silent
    (sha1 : List Nat → List Nat) (login r1 r2 : List Nat)
    (proofValue key : Nat)
    (hguard : reconnectGuard login proofValue (some key) = true)
    (hdigest : sha1Of sha1 [login, feed (fromBytesLe r1),
        feed proofValue, feed key] = r2) :
    reconnectProofStep sha1 login r1 r2 proofValue (some key)
        false =
      ReconnectOutcome.closeVersionSilent := by
  have hv : verifyReconnectProof sha1 login r1 proofValue key r2 =
      true := (verifyReconnectProof_iff sha1 login r1 proofValue
        key r2).mpr hdigest
  simp [reconnectProofStep, hguard, hv]

/-- Success arm: guard, digest, and version good —
authenticated with the two-byte `[3, 0]` reply. -/
theorem reconnectProofStep_authenticated
    (sha1 : List Nat → List Nat) (login r1 r2 : List Nat)
    (proofValue key : Nat)
    (hguard : reconnectGuard login proofValue (some key) = true)
    (hdigest : sha1Of sha1 [login, feed (fromBytesLe r1),
        feed proofValue, feed key] = r2) :
    reconnectProofStep sha1 login r1 r2 proofValue (some key)
        true =
      ReconnectOutcome.authenticated [3, 0] := by
  have hv : verifyReconnectProof sha1 login r1 proofValue key r2 =
      true := (verifyReconnectProof_iff sha1 login r1 proofValue
        key r2).mpr hdigest
  simp [reconnectProofStep, hguard, hv, logonFailure_pins.2.1]

/-- Both-sides reconnect agreement: a nonempty login, nonzero
values, the client's own computed `R2`, and a good version
verdict authenticate. -/
theorem reconnectProofStep_self_authenticates
    (sha1 : List Nat → List Nat) (login r1 : List Nat)
    (proofValue key : Nat) (hlogin : login ≠ [])
    (hpv : proofValue ≠ 0) (hkey : key ≠ 0) :
    reconnectProofStep sha1 login r1
        (sha1Of sha1 [login, feed (fromBytesLe r1),
          feed proofValue, feed key])
        proofValue (some key) true =
      ReconnectOutcome.authenticated [3, 0] :=
  reconnectProofStep_authenticated sha1 login r1 _ proofValue key
    ((reconnectGuard_some_iff login proofValue key).mpr
      ⟨hlogin, hpv, hkey⟩) rfl

end AzerothSpec.Srp
