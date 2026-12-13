import AzerothSpec.OpcodeTheorems

/-!
Axiom audit for the opcode dispatch totality theorems
(opcode seam JEF-328, slice JEF-377).

Every theorem in `AzerothSpec.OpcodeTheorems` is listed
below with `#print axioms`. A clean audit prints, per
theorem, either "does not depend on any axioms" or a
dependency list drawn only from `propext`,
`Classical.choice`, and `Quot.sound`. Any other entry (a
stub-proof axiom, or the native-code axiom
`Lean.ofReduceBool`) fails the CI gate. This file is
imported by the library root so `lake build` prints the
full audit on every build.
-/

/-! ## Finite enumerations (theorem-side fixtures) -/
#print axioms AzerothSpec.Opcode.mem_allStatuses
#print axioms AzerothSpec.Opcode.mem_allProcessings
#print axioms AzerothSpec.Opcode.mem_allFlags
#print axioms AzerothSpec.Opcode.enumeration_lengths
#print axioms AzerothSpec.Opcode.enumeration_nodup

/-! ## P-OPC-1: table census -/
#print axioms AzerothSpec.Opcode.opcodeTable_length
#print axioms AzerothSpec.Opcode.numMsgTypes_eq
#print axioms AzerothSpec.Opcode.opcodeTable_length_eq_numMsgTypes
#print axioms AzerothSpec.Opcode.maxClientPacketSize_eq
#print axioms AzerothSpec.Opcode.count_registered
#print axioms AzerothSpec.Opcode.count_unregistered
#print axioms AzerothSpec.Opcode.count_status_never
#print axioms AzerothSpec.Opcode.count_status_loggedIn
#print axioms AzerothSpec.Opcode.count_status_authed
#print axioms AzerothSpec.Opcode.count_status_transfer
#print axioms AzerothSpec.Opcode.count_status_loggedInOrRecentlyLoggedOut
#print axioms AzerothSpec.Opcode.count_status_unhandled
#print axioms AzerothSpec.Opcode.status_counts_sum
#print axioms AzerothSpec.Opcode.count_processing_world
#print axioms AzerothSpec.Opcode.count_processing_map
#print axioms AzerothSpec.Opcode.count_processing_spells
#print axioms AzerothSpec.Opcode.count_processing_movement
#print axioms AzerothSpec.Opcode.count_processing_async
#print axioms AzerothSpec.Opcode.count_processing_maxType
#print axioms AzerothSpec.Opcode.processing_counts_sum
#print axioms AzerothSpec.Opcode.count_never_maxType
#print axioms AzerothSpec.Opcode.unregistered_slots
#print axioms AzerothSpec.Opcode.unhandled_slots
#print axioms AzerothSpec.Opcode.empty_row_slots
#print axioms AzerothSpec.Opcode.loggedIn_maxType_slots
#print axioms AzerothSpec.Opcode.never_live_slots
#print axioms AzerothSpec.Opcode.transfer_slots
#print axioms AzerothSpec.Opcode.loggedInOrRecentlyLoggedOut_slots
#print axioms AzerothSpec.Opcode.authed_slots
#print axioms AzerothSpec.Opcode.opcodeMeta_unregistered_pins
#print axioms AzerothSpec.Opcode.opcodeMeta_special_pins
#print axioms AzerothSpec.Opcode.opcodeMeta_joint_pins
#print axioms AzerothSpec.Opcode.opcodeMeta_eq_none_iff
#print axioms AzerothSpec.Opcode.opcodeMeta_of_lt
#print axioms AzerothSpec.Opcode.lt_of_opcodeMeta_eq_some
#print axioms AzerothSpec.Opcode.mem_zipIdx_of_opcodeMeta
#print axioms AzerothSpec.Opcode.lookupOpcode_eq_some_iff
#print axioms AzerothSpec.Opcode.lookupOpcode_eq_none_iff
#print axioms AzerothSpec.Opcode.lookupOpcode_pins

/-! ## P-OPC-1: status and processing codes -/
#print axioms AzerothSpec.Opcode.statusCode_pins
#print axioms AzerothSpec.Opcode.statusOfCode_statusCode
#print axioms AzerothSpec.Opcode.statusOfCode_of_ge_six
#print axioms AzerothSpec.Opcode.statusOfCode_eq_none_iff
#print axioms AzerothSpec.Opcode.statusCode_statusOfCode
#print axioms AzerothSpec.Opcode.statusCode_injective
#print axioms AzerothSpec.Opcode.statusCode_lt_six
#print axioms AzerothSpec.Opcode.processingCode_pins
#print axioms AzerothSpec.Opcode.processingOfCode_processingCode
#print axioms AzerothSpec.Opcode.processingOfCode_of_ge_six
#print axioms AzerothSpec.Opcode.processingOfCode_eq_none_iff
#print axioms AzerothSpec.Opcode.processingCode_processingOfCode
#print axioms AzerothSpec.Opcode.processingCode_injective
#print axioms AzerothSpec.Opcode.processingCode_lt_six
#print axioms AzerothSpec.Opcode.processing_alias_pins
#print axioms AzerothSpec.Opcode.emptyOpcodeMeta_fields

/-! ## P-OPC-4: header range check -/
#print axioms AzerothSpec.Opcode.headerCheck_eq_none_iff
#print axioms AzerothSpec.Opcode.headerCheck_sizeTooSmall
#print axioms AzerothSpec.Opcode.headerCheck_sizeTooLarge
#print axioms AzerothSpec.Opcode.headerCheck_opcodeOutOfRange
#print axioms AzerothSpec.Opcode.headerCheck_sizeTooSmall_iff
#print axioms AzerothSpec.Opcode.headerCheck_sizeTooLarge_iff
#print axioms AzerothSpec.Opcode.headerCheck_opcodeOutOfRange_iff
#print axioms AzerothSpec.Opcode.headerCheck_some_fields
#print axioms AzerothSpec.Opcode.malformedSize_pins
#print axioms AzerothSpec.Opcode.malformedOpcode_pins
#print axioms AzerothSpec.Opcode.malformed_shapes_distinct
#print axioms AzerothSpec.Opcode.headerCheck_boundary_pins
#print axioms AzerothSpec.Opcode.payloadLen_eq
#print axioms AzerothSpec.Opcode.payloadLen_add_of_accepted
#print axioms AzerothSpec.Opcode.payloadLen_pins

/-! ## P-OPC-2/P-OPC-3: socket bypass -/
#print axioms AzerothSpec.Opcode.special_opcode_pins
#print axioms AzerothSpec.Opcode.special_opcodes_lt
#print axioms AzerothSpec.Opcode.socketRoute_ping
#print axioms AzerothSpec.Opcode.socketRoute_ping_iff
#print axioms AzerothSpec.Opcode.socketRoute_auth_iff
#print axioms AzerothSpec.Opcode.socketRoute_closeReauth_iff
#print axioms AzerothSpec.Opcode.socketRoute_forward_iff
#print axioms AzerothSpec.Opcode.socketRoute_closeUnauthed_iff
#print axioms AzerothSpec.Opcode.socketRoute_exhaustive
#print axioms AzerothSpec.Opcode.socketRoute_counts_with_session
#print axioms AzerothSpec.Opcode.socketRoute_counts_without_session

/-! ## P-OPC-5: chat reroute and queue admission -/
#print axioms AzerothSpec.Opcode.chatProcessing_async_pins
#print axioms AzerothSpec.Opcode.chatProcessing_map_pins
#print axioms AzerothSpec.Opcode.chatProcessing_world_pins
#print axioms AzerothSpec.Opcode.chatProcessing_async_iff
#print axioms AzerothSpec.Opcode.chatProcessing_map_iff
#print axioms AzerothSpec.Opcode.chatProcessing_range
#print axioms AzerothSpec.Opcode.chatProcessing_ne_maxType
#print axioms AzerothSpec.Opcode.chatTypeFromBytes_mod_congr
#print axioms AzerothSpec.Opcode.chatTypeFromBytes_lt
#print axioms AzerothSpec.Opcode.chatTypeFromBytes_pins
#print axioms AzerothSpec.Opcode.queueAdmission_chat_rerouted
#print axioms AzerothSpec.Opcode.queueAdmission_ignore_chatType
#print axioms AzerothSpec.Opcode.queueAdmission_dropSilently_iff
#print axioms AzerothSpec.Opcode.queueAdmission_maxType_drop
#print axioms AzerothSpec.Opcode.queueAdmission_queue_row
#print axioms AzerothSpec.Opcode.queueAdmission_queue_cases
#print axioms AzerothSpec.Opcode.queueAdmission_queue_ne_maxType
#print axioms AzerothSpec.Opcode.queueAdmission_chat_pins
#print axioms AzerothSpec.Opcode.queueAdmission_slot_census

/-! ## P-OPC-6/P-OPC-7: status filter -/
#print axioms AzerothSpec.Opcode.statusStep_loggedIn_silent_recent
#print axioms AzerothSpec.Opcode.statusStep_loggedIn_unexpected
#print axioms AzerothSpec.Opcode.statusStep_loggedIn_execute
#print axioms AzerothSpec.Opcode.statusStep_loggedIn_silent_transfer
#print axioms AzerothSpec.Opcode.statusStep_loggedInOrRecentlyLoggedOut_unexpected
#print axioms AzerothSpec.Opcode.statusStep_loggedInOrRecentlyLoggedOut_execute
#print axioms AzerothSpec.Opcode.statusStep_transfer_noPlayer
#print axioms AzerothSpec.Opcode.statusStep_transfer_stillInWorld
#print axioms AzerothSpec.Opcode.statusStep_transfer_execute
#print axioms AzerothSpec.Opcode.statusStep_authed_stillInQueue
#print axioms AzerothSpec.Opcode.statusStep_authed_execute
#print axioms AzerothSpec.Opcode.statusStep_never
#print axioms AzerothSpec.Opcode.statusStep_unhandled
#print axioms AzerothSpec.Opcode.statusStep_execute_iff
#print axioms AzerothSpec.Opcode.statusStep_dropSilent_iff
#print axioms AzerothSpec.Opcode.statusStep_unexpected_notLoggedIn_iff
#print axioms AzerothSpec.Opcode.statusStep_unexpected_notLoggedInNotRecent_iff
#print axioms AzerothSpec.Opcode.statusStep_unexpected_stillInWorld_iff
#print axioms AzerothSpec.Opcode.statusStep_unexpected_stillInQueue_iff
#print axioms AzerothSpec.Opcode.statusStep_dropNotAllowed_iff
#print axioms AzerothSpec.Opcode.statusStep_dropUnhandled_iff
#print axioms AzerothSpec.Opcode.statusStep_ne_dropWrongStatus
#print axioms AzerothSpec.Opcode.statusStep_ne_floodBreak
#print axioms AzerothSpec.Opcode.statusStep_snd_eq_of_ne_authed
#print axioms AzerothSpec.Opcode.statusStep_flags_preserved
#print axioms AzerothSpec.Opcode.statusStep_recentlyLoggedOut_false_iff
#print axioms AzerothSpec.Opcode.statusStep_flags_change_iff
#print axioms AzerothSpec.Opcode.statusStep_combo_census
#print axioms AzerothSpec.Opcode.statusStep_reason_census
#print axioms AzerothSpec.Opcode.statusStep_execute_counts_by_status
#print axioms AzerothSpec.Opcode.statusStep_silent_counts_by_status
#print axioms AzerothSpec.Opcode.statusStepByCode_statusCode
#print axioms AzerothSpec.Opcode.statusStepByCode_of_ge_six
#print axioms AzerothSpec.Opcode.statusStepByCode_wrongStatus_iff
#print axioms AzerothSpec.Opcode.statusStepByCode_ne_wrong_of_statusCode
#print axioms AzerothSpec.Opcode.table_statusStepByCode_ne_wrongStatus

/-! ## P-OPC-8: flood gate -/
#print axioms AzerothSpec.Opcode.flood_list_lengths
#print axioms AzerothSpec.Opcode.flood_list_nodup
#print axioms AzerothSpec.Opcode.flood_list_bounds
#print axioms AzerothSpec.Opcode.floodExemptB_true_iff
#print axioms AzerothSpec.Opcode.floodVerySlowB_true_iff
#print axioms AzerothSpec.Opcode.floodSlowB_true_iff
#print axioms AzerothSpec.Opcode.flood_range_census
#print axioms AzerothSpec.Opcode.flood_limit_pins
#print axioms AzerothSpec.Opcode.allowPacket_exempt
#print axioms AzerothSpec.Opcode.allowPacket_total
#print axioms AzerothSpec.Opcode.allowPacket_slow
#print axioms AzerothSpec.Opcode.allowPacket_verySlow
#print axioms AzerothSpec.Opcode.allowPacket_verdict_iff
#print axioms AzerothSpec.Opcode.allowPacket_refusal_counted
#print axioms AzerothSpec.Opcode.allowPacket_counters_mono
#print axioms AzerothSpec.Opcode.allowPacket_verySlow_counts_as_slow
#print axioms AzerothSpec.Opcode.allowPacket_boundary_pins
#print axioms AzerothSpec.Opcode.floodKicks_eq
#print axioms AzerothSpec.Opcode.floodKicks_eq_true_iff
#print axioms AzerothSpec.Opcode.floodKicks_default
#print axioms AzerothSpec.Opcode.floodKicks_pins

/-! ## P-OPC-6/P-OPC-8: queued processing (flood, then status) -/
#print axioms AzerothSpec.Opcode.processPacket_of_allowed
#print axioms AzerothSpec.Opcode.processPacket_of_refused
#print axioms AzerothSpec.Opcode.processPacket_floodBreak_iff
#print axioms AzerothSpec.Opcode.processPacket_fst_eq_iff
#print axioms AzerothSpec.Opcode.processPacket_execute_iff
#print axioms AzerothSpec.Opcode.processPacket_dropUnhandled_iff
#print axioms AzerothSpec.Opcode.processPacket_flood_counters
#print axioms AzerothSpec.Opcode.processPacket_refusal_flags
#print axioms AzerothSpec.Opcode.processPacket_refusal_preserves_recentlyLoggedOut
#print axioms AzerothSpec.Opcode.processPacket_ne_dropWrongStatus

/-! ## P-OPC-6: log levels and final dispositions -/
#print axioms AzerothSpec.Opcode.logLevelOfDispatch_pins
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_pins
#print axioms AzerothSpec.Opcode.logLevelOfDispatch_none_iff
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_execute_iff
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_dropSilent_iff
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_dropLogged_iff
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_injective
#print axioms AzerothSpec.Opcode.dispositionOfDispatch_ne_socket

/-! ## Inbound composition: header, bypass, admission -/
#print axioms AzerothSpec.Opcode.inboundPacket_malformed
#print axioms AzerothSpec.Opcode.inboundPacket_ping
#print axioms AzerothSpec.Opcode.inboundPacket_auth
#print axioms AzerothSpec.Opcode.inboundPacket_reauth
#print axioms AzerothSpec.Opcode.inboundPacket_unauthed
#print axioms AzerothSpec.Opcode.inboundPacket_forward_drop
#print axioms AzerothSpec.Opcode.inboundPacket_queued_of_admission
#print axioms AzerothSpec.Opcode.inboundPacket_queued_iff
#print axioms AzerothSpec.Opcode.inboundPacket_queued_opcode_lt
#print axioms AzerothSpec.Opcode.inboundPacket_queued_forward
#print axioms AzerothSpec.Opcode.inboundPacket_done_range
#print axioms AzerothSpec.Opcode.inboundPacket_ne_done_execute
#print axioms AzerothSpec.Opcode.inboundPacket_ping_irrelevant
#print axioms AzerothSpec.Opcode.inboundPacket_auth_irrelevant
#print axioms AzerothSpec.Opcode.inboundPacket_chatType_irrelevant_of_ne
#print axioms AzerothSpec.Opcode.inbound_slot_census_with_session
#print axioms AzerothSpec.Opcode.inbound_slot_census_without_session
#print axioms AzerothSpec.Opcode.inbound_slot_census_malformed_size
#print axioms AzerothSpec.Opcode.inbound_queued_status_census
#print axioms AzerothSpec.Opcode.inbound_chat_queued_census
#print axioms AzerothSpec.Opcode.inboundPacket_cases
#print axioms AzerothSpec.Opcode.processPacket_cases

/-! ## P-OPC-8/P-OPC-10: fan-in and the update drain -/
#print axioms AzerothSpec.Opcode.enqueuePacket_eq_append
#print axioms AzerothSpec.Opcode.enqueuePacket_length
#print axioms AzerothSpec.Opcode.enqueuePacket_mem_iff
#print axioms AzerothSpec.Opcode.enqueuePacket_cons
#print axioms AzerothSpec.Opcode.enqueuePacket_all_lt
#print axioms AzerothSpec.Opcode.drainFrom_nil
#print axioms AzerothSpec.Opcode.drainFrom_cons_none
#print axioms AzerothSpec.Opcode.drainFrom_cons_floodBreak
#print axioms AzerothSpec.Opcode.drainFrom_cons_continue
#print axioms AzerothSpec.Opcode.drainFrom_length_accounting
#print axioms AzerothSpec.Opcode.drainFrom_skippedZero_of_all_lt
#print axioms AzerothSpec.Opcode.drainFrom_skipped_pos_exists
#print axioms AzerothSpec.Opcode.drainFrom_dispatches_ne_wrongStatus
#print axioms AzerothSpec.Opcode.drainFrom_floodKicked_implies
#print axioms AzerothSpec.Opcode.drainFrom_remaining_implies_flood
#print axioms AzerothSpec.Opcode.drainFrom_no_flood_clean
#print axioms AzerothSpec.Opcode.drainPackets_nil
#print axioms AzerothSpec.Opcode.drainPackets_cons_reset
#print axioms AzerothSpec.Opcode.drainPackets_length_accounting
#print axioms AzerothSpec.Opcode.drainPackets_skippedZero_of_all_lt
#print axioms AzerothSpec.Opcode.drainPackets_dispatches_ne_wrongStatus
#print axioms AzerothSpec.Opcode.drainFrom_floodBreak_pin
#print axioms AzerothSpec.Opcode.drainFrom_skipped_pin

/-! ## P-OPC-9: dead arms unreachable from production entries -/
#print axioms AzerothSpec.Opcode.opcodeMeta_unhandled_cases
#print axioms AzerothSpec.Opcode.unhandled_never_queued
#print axioms AzerothSpec.Opcode.production_ne_dropUnhandled
#print axioms AzerothSpec.Opcode.production_skippedUnknown_zero
#print axioms AzerothSpec.Opcode.dispatch_reachability_pins
