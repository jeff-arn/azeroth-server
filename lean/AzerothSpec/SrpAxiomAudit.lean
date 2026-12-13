import AzerothSpec.SrpTheorems

/-!
Axiom audit for the SRP6 logon handshake theorems (SRP seam
JEF-327, slice JEF-365).

Every theorem in `AzerothSpec.SrpTheorems` is listed below with
`#print axioms`. A clean audit prints, per theorem, either "does
not depend on any axioms" or a dependency list drawn only from
`propext`, `Classical.choice`, and `Quot.sound`. Any other entry
(a stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is imported by
the library root so `lake build` prints the full audit on every
build.
-/

/-! ## Encode substrate: byte round trips -/
#print axioms AzerothSpec.Srp.lt_pow_succ_self
#print axioms AzerothSpec.Srp.fromBytesLe_nil
#print axioms AzerothSpec.Srp.fromBytesLe_cons
#print axioms AzerothSpec.Srp.fromBytesLe_singleton
#print axioms AzerothSpec.Srp.fromBytesLe_append
#print axioms AzerothSpec.Srp.fromBytesLe_replicate_zero
#print axioms AzerothSpec.Srp.toBytesLeGo_succ_succ
#print axioms AzerothSpec.Srp.toBytesLeGo_spec
#print axioms AzerothSpec.Srp.fromBytesLe_toBytesLe
#print axioms AzerothSpec.Srp.toBytesLe_zero
#print axioms AzerothSpec.Srp.toBytesLe_pins
#print axioms AzerothSpec.Srp.mem_toBytesLeGo_lt
#print axioms AzerothSpec.Srp.mem_toBytesLe_lt
#print axioms AzerothSpec.Srp.feed_eq
#print axioms AzerothSpec.Srp.feed_zero
#print axioms AzerothSpec.Srp.toBytesLePadded_length
#print axioms AzerothSpec.Srp.toBytesLePadded_length_ge
#print axioms AzerothSpec.Srp.fromBytesLe_toBytesLePadded
#print axioms AzerothSpec.Srp.toBytesLePadded_zero
#print axioms AzerothSpec.Srp.sha1Of_nil
#print axioms AzerothSpec.Srp.sha1Of_singleton
#print axioms AzerothSpec.Srp.sha1Of_pair

/-! ## Encode substrate: hex round trips -/
#print axioms AzerothSpec.Srp.foldl_acc_mul_add
#print axioms AzerothSpec.Srp.fromHexNibbles_nil
#print axioms AzerothSpec.Srp.fromHexNibbles_append
#print axioms AzerothSpec.Srp.fromHexNibbles_singleton
#print axioms AzerothSpec.Srp.fromHexNibbles_cons_zero
#print axioms AzerothSpec.Srp.toHexGo_succ_succ
#print axioms AzerothSpec.Srp.toHexGo_spec
#print axioms AzerothSpec.Srp.fromHexNibbles_toHexNibbles
#print axioms AzerothSpec.Srp.toHexNibbles_zero
#print axioms AzerothSpec.Srp.mem_toHexGo_lt
#print axioms AzerothSpec.Srp.mem_toHexNibbles_lt
#print axioms AzerothSpec.Srp.parseHex_pins
#print axioms AzerothSpec.Srp.hexOrZero_none
#print axioms AzerothSpec.Srp.hexOrZero_some
#print axioms AzerothSpec.Srp.hexOrZero_some_toHexNibbles
#print axioms AzerothSpec.Srp.hexOrZero_cons_zero
#print axioms AzerothSpec.Srp.parseNonzeroHex_eq_some_iff
#print axioms AzerothSpec.Srp.parseNonzeroHex_eq_none_iff
#print axioms AzerothSpec.Srp.bytesToHexNibbles_length
#print axioms AzerothSpec.Srp.mem_bytesToHexNibbles_lt

/-! ## Encode substrate: modular exponentiation -/
#print axioms AzerothSpec.Srp.modPowGo_succ
#print axioms AzerothSpec.Srp.modPowGo_spec
#print axioms AzerothSpec.Srp.modPow_eq_pow_mod
#print axioms AzerothSpec.Srp.modPow_zero_modulus
#print axioms AzerothSpec.Srp.modPow_lt
#print axioms AzerothSpec.Srp.modPow_zero_exp_primeN
#print axioms AzerothSpec.Srp.modPow_one_exp_primeN
#print axioms AzerothSpec.Srp.modPow_modEq_pow

/-! ## Constants and byte utilities -/
#print axioms AzerothSpec.Srp.primeN_bounds
#print axioms AzerothSpec.Srp.primeN_coprime_generator
#print axioms AzerothSpec.Srp.command_and_result_bytes
#print axioms AzerothSpec.Srp.result_bytes_distinct
#print axioms AzerothSpec.Srp.versionChallenge_length
#print axioms AzerothSpec.Srp.getByte_nil
#print axioms AzerothSpec.Srp.getByte_zero_cons
#print axioms AzerothSpec.Srp.getByte_of_length_le
#print axioms AzerothSpec.Srp.xorBytes_length
#print axioms AzerothSpec.Srp.xorBytes_self

/-! ## Big-endian decode and forced randomness (EXC-SRP-6) -/
#print axioms AzerothSpec.Srp.fromBytesBe_append
#print axioms AzerothSpec.Srp.fromBytesBe_cons
#print axioms AzerothSpec.Srp.fromBytesBe_eq_reverse
#print axioms AzerothSpec.Srp.or_one_mod_two
#print axioms AzerothSpec.Srp.le_of_testBit_seven
#print axioms AzerothSpec.Srp.or_128_ge
#print axioms AzerothSpec.Srp.forceFirstByte_pins
#print axioms AzerothSpec.Srp.forceFirstByte_length
#print axioms AzerothSpec.Srp.forceLastByte_reverse
#print axioms AzerothSpec.Srp.forceLastByte_length
#print axioms AzerothSpec.Srp.forcedRandomValue_nil
#print axioms AzerothSpec.Srp.forcedRandomValue_odd

/-! ## Verifier -/
#print axioms AzerothSpec.Srp.generateSalt_eq
#print axioms AzerothSpec.Srp.generateSalt_odd
#print axioms AzerothSpec.Srp.shaPassHash_length
#print axioms AzerothSpec.Srp.shaPassHash_length_of_digest20
#print axioms AzerothSpec.Srp.shaPassHash_congr
#print axioms AzerothSpec.Srp.mDigestOf_length
#print axioms AzerothSpec.Srp.mDigestOf_zero
#print axioms AzerothSpec.Srp.mDigestOf_of_length_gt
#print axioms AzerothSpec.Srp.mDigestOf_of_length_le
#print axioms AzerothSpec.Srp.mDigestOf_fromBytesBe_of_le
#print axioms AzerothSpec.Srp.verifierX_eq
#print axioms AzerothSpec.Srp.calculateVerifier_eq
#print axioms AzerothSpec.Srp.calculateVerifier_lt
#print axioms AzerothSpec.Srp.calculateVerifier_zero_salt
#print axioms AzerothSpec.Srp.calculateVerifier_none_identity
#print axioms AzerothSpec.Srp.calculateVerifier_some_toHexNibbles
#print axioms AzerothSpec.Srp.passwordMatchesVerifier_iff
#print axioms AzerothSpec.Srp.passwordMatchesVerifier_self
#print axioms AzerothSpec.Srp.passwordMatchesVerifier_garbage_salt
#print axioms AzerothSpec.Srp.passwordMatchesVerifier_padded_stored

/-! ## Ephemeral and the broken-row gate -/
#print axioms AzerothSpec.Srp.hostPublicB_eq
#print axioms AzerothSpec.Srp.hostPublicB_lt
#print axioms AzerothSpec.Srp.hostPublicB_modEq
#print axioms AzerothSpec.Srp.hostEphemeralWithB_fields
#print axioms AzerothSpec.Srp.hostEphemeral_b
#print axioms AzerothSpec.Srp.hostEphemeral_publicB
#print axioms AzerothSpec.Srp.publicBBytes32_roundtrip
#print axioms AzerothSpec.Srp.publicBBytes32_length
#print axioms AzerothSpec.Srp.saltWireBytes_eq
#print axioms AzerothSpec.Srp.saltWireBytes_roundtrip
#print axioms AzerothSpec.Srp.dbGate_eq_some_iff
#print axioms AzerothSpec.Srp.dbGate_eq_none_iff
#print axioms AzerothSpec.Srp.dbGate_some_nonzero
#print axioms AzerothSpec.Srp.dbGate_rejects_unparseable_v
#print axioms AzerothSpec.Srp.dbGate_rejects_zero_v
#print axioms AzerothSpec.Srp.dbGate_rejects_unparseable_s
#print axioms AzerothSpec.Srp.dbGate_rejects_zero_s
#print axioms AzerothSpec.Srp.challengeFailure_eq
#print axioms AzerothSpec.Srp.challengeFailure_length
#print axioms AzerothSpec.Srp.challengeFailure_noaccess_pin
#print axioms AzerothSpec.Srp.logonChallengeSuccess_some
#print axioms AzerothSpec.Srp.logonChallengeSuccess_none_ge
#print axioms AzerothSpec.Srp.logonChallengeSuccess_none_lt
#print axioms AzerothSpec.Srp.logonChallengeSuccess_length_none_ge
#print axioms AzerothSpec.Srp.logonChallengeSuccess_length_some

/-! ## SessionKey: the `A` guard and session-key agreement -/
#print axioms AzerothSpec.Srp.aAccepted_iff
#print axioms AzerothSpec.Srp.aAccepted_eq_mod_ne
#print axioms AzerothSpec.Srp.aAccepted_zero
#print axioms AzerothSpec.Srp.aAccepted_primeN
#print axioms AzerothSpec.Srp.aAccepted_mul_primeN
#print axioms AzerothSpec.Srp.aAccepted_of_pos_lt
#print axioms AzerothSpec.Srp.clientPublicA_eq_pow_mod
#print axioms AzerothSpec.Srp.aAccepted_clientPublicA
#print axioms AzerothSpec.Srp.scramblerU_eq
#print axioms AzerothSpec.Srp.sessionValueS_eq_pow_mod
#print axioms AzerothSpec.Srp.sessionValueS_lt
#print axioms AzerothSpec.Srp.clientSessionValueS_eq_pow_mod
#print axioms AzerothSpec.Srp.session_agreement_core
#print axioms AzerothSpec.Srp.session_key_agreement
#print axioms AzerothSpec.Srp.verifier_session_agreement
#print axioms AzerothSpec.Srp.verifier_session_key_agreement
#print axioms AzerothSpec.Srp.hashSessionKey_length
#print axioms AzerothSpec.Srp.calculateSessionKey_rejected
#print axioms AzerothSpec.Srp.calculateSessionKey_rejected_k
#print axioms AzerothSpec.Srp.calculateSessionKey_accepted
#print axioms AzerothSpec.Srp.calculateSessionKey_accepted_fields
#print axioms AzerothSpec.Srp.calculateSessionKey_client_agreement
#print axioms AzerothSpec.Srp.calculateSessionKey_client_agreement_minimal
#print axioms AzerothSpec.Srp.calculateSessionKey_client_agreement_padded32

/-! ## Proofs and proof-stage packets -/
#print axioms AzerothSpec.Srp.proofT3_eq
#print axioms AzerothSpec.Srp.expectedProofM_eq
#print axioms AzerothSpec.Srp.calculateProof_m
#print axioms AzerothSpec.Srp.calculateProof_fields
#print axioms AzerothSpec.Srp.proofMatches_iff
#print axioms AzerothSpec.Srp.proofMatches_self
#print axioms AzerothSpec.Srp.proofMatches_false_of_ne
#print axioms AzerothSpec.Srp.proofMatches_calculateProof
#print axioms AzerothSpec.Srp.serverProofM2_eq
#print axioms AzerothSpec.Srp.sessionKeyHex_eq
#print axioms AzerothSpec.Srp.sessionKeyHex_parse
#print axioms AzerothSpec.Srp.u32Le_u16Le_length
#print axioms AzerothSpec.Srp.u32Le_u16Le_pins
#print axioms AzerothSpec.Srp.logonFailure_eq
#print axioms AzerothSpec.Srp.logonFailure_length
#print axioms AzerothSpec.Srp.logonFailure_pins
#print axioms AzerothSpec.Srp.logonProofSuccess_lt_6299
#print axioms AzerothSpec.Srp.logonProofSuccess_mid
#print axioms AzerothSpec.Srp.logonProofSuccess_ge_8089
#print axioms AzerothSpec.Srp.logonProofSuccess_build5875_pin
#print axioms AzerothSpec.Srp.wrongPasswordReply_of_gt
#print axioms AzerothSpec.Srp.wrongPasswordReply_of_le
#print axioms AzerothSpec.Srp.wrongPasswordReply_pins

/-! ## The logon proof step: every arm in handler order -/
#print axioms AzerothSpec.Srp.logonProofStep_rejectA
#print axioms AzerothSpec.Srp.logonProofStep_wrongPassword_of_mismatch
#print axioms AzerothSpec.Srp.logonProofStep_mismatch_precedes_version
#print axioms AzerothSpec.Srp.logonProofStep_wrongPassword_of_pin_fail
#print axioms AzerothSpec.Srp.logonProofStep_versionInvalid
#print axioms AzerothSpec.Srp.logonProofStep_authenticated
#print axioms AzerothSpec.Srp.logonProofStep_honest_client_authenticates

/-! ## Reconnect -/
#print axioms AzerothSpec.Srp.randomBiguint_eq
#print axioms AzerothSpec.Srp.randomBiguint_odd
#print axioms AzerothSpec.Srp.reconnectChallenge_fst
#print axioms AzerothSpec.Srp.reconnectChallenge_snd
#print axioms AzerothSpec.Srp.reconnectChallenge_snd_length
#print axioms AzerothSpec.Srp.reconnectGuard_none
#print axioms AzerothSpec.Srp.reconnectGuard_some_iff
#print axioms AzerothSpec.Srp.reconnectGuard_rejects_empty_login
#print axioms AzerothSpec.Srp.reconnectGuard_rejects_zero_proof
#print axioms AzerothSpec.Srp.reconnectGuard_rejects_zero_key
#print axioms AzerothSpec.Srp.verifyReconnectProof_iff
#print axioms AzerothSpec.Srp.verifyReconnectProof_self
#print axioms AzerothSpec.Srp.verifyReconnectProof_false_of_ne
#print axioms AzerothSpec.Srp.reconnectProofStep_guard
#print axioms AzerothSpec.Srp.reconnectProofStep_guard_none
#print axioms AzerothSpec.Srp.reconnectProofStep_invalid
#print axioms AzerothSpec.Srp.reconnectProofStep_invalid_precedes_version
#print axioms AzerothSpec.Srp.reconnectProofStep_version_silent
#print axioms AzerothSpec.Srp.reconnectProofStep_authenticated
#print axioms AzerothSpec.Srp.reconnectProofStep_self_authenticates
