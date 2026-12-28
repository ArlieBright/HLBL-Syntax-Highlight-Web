export interface HlblSample {
  id: string;
  label: string;
  filename: string;
  code: string;
}

export const SAMPLES: HlblSample[] = [
  {
    id: 'reactor-batch',
    label: 'Batch Reactor Sequence (IND)',
    filename: 'reactor_batch.s',
    code: `{ =========================================================================
  Foxboro I/A Series HLBL Sample: Batch Reactor Charging & Heating Sequence
  Block Type: Independent Sequence (IND)
  ========================================================================= }

#include "plant_limits.i"

INDEPENDENT_SEQUENCE REACTOR_BATCH

CONSTANTS
    TARGET_TEMP   = 115.0;
    MAX_SAFE_TEMP = 135.0;
    CHARGE_TARGET = 500.0;
    CHARGE_TIMOUT = 120;
    HOLD_SECONDS  = 300;

VARIABLES
    heat_cycles   : I;
    charge_ok     : B;
    status_text   : S;
    temp_history  : R[10];

USER_LABELS
    reactor_tt    : RI0001;
    reactor_lt    : RI0002;
    inlet_xv      : BO0001;
    steam_xv      : BO0002;
    agitator_cmd  : BO0003;
    interlock_ok  : BI0001;
    jacket_sp     : :REAC1:TIC101.SPT;

SUBROUTINES
    SUBROUTINE check_safety(max_t : R);
    VARIABLES
        over_temp : B;
    STATEMENTS
        over_temp := (reactor_tt > max_t) OR BAD(reactor_tt);
        IF over_temp OR (NOT interlock_ok) THEN
            inlet_xv := FALSE;
            steam_xv := FALSE;
            SENDMSG("SAFETY TRIP: Reactor interlock or high temp!", 1);
            ABORT;
        ENDIF;
    ENDSUBROUTINE

    SUBROUTINE close_all_valves();
    STATEMENTS
        inlet_xv := FALSE;
        steam_xv := FALSE;
        agitator_cmd := FALSE;
    ENDSUBROUTINE

STATEMENTS
    $$INITIALIZE$$
    CALL close_all_valves();
    charge_ok := FALSE;
    heat_cycles := 0;
    status_text := "Initializing Reactor Batch";
    SENDMSG(status_text, 2);

    <<CHARGE_PHASE>>
    $$CHARGING$$
    CALL check_safety(MAX_SAFE_TEMP);
    inlet_xv := TRUE;
    START_TIMER(TIMER);

    WAIT UNTIL (reactor_lt >= CHARGE_TARGET) AFTER CHARGE_TIMOUT GOTO CHARGE_TIMEOUT;

    inlet_xv := FALSE;
    charge_ok := TRUE;
    STOP_TIMER(TIMER);
    SENDMSG("Charging complete - starting agitation", 2);

    <<HEAT_PHASE>>
    $$HEATING$$
    agitator_cmd := TRUE;
    steam_xv := TRUE;
    jacket_sp := TARGET_TEMP;

    WHILE reactor_tt < TARGET_TEMP DO
        CALL check_safety(MAX_SAFE_TEMP);
        heat_cycles := heat_cycles + 1;
        IF heat_cycles > 10 THEN
            EXITLOOP;
        ENDIF;
        temp_history[heat_cycles] := reactor_tt;
        WAIT 5;
    ENDWHILE;

    $$HOLDING$$
    SENDMSG("Holding at target reaction temperature", 2);
    WAIT HOLD_SECONDS;

    $$COMPLETE$$
    steam_xv := FALSE;
    SENDCONF("Batch hold complete. Confirm transfer to drain sequence?", 1);
    ACTIVATE(:REAC1:DRAIN_DEP);
    GOTO CLEANUP;

    <<CHARGE_TIMEOUT>>
    $$TIMEOUT_ALARM$$
    CALL close_all_valves();
    SENDMSG("ALARM: Reactor charge timed out!", 1);
    RETRY;

    <<CLEANUP>>
    $$SHUTDOWN$$
    CALL close_all_valves();
    IF charge_ok THEN
        SENDMSG("Reactor batch sequence finished cleanly", 2);
    ENDIF;

ENDSEQUENCE
`,
  },
  {
    id: 'cip-dependent',
    label: 'CIP Rinse Sequence (DEP + MONITOR)',
    filename: 'cip_rinse.s',
    code: `{ Dependent Sequence for Automated Clean-In-Place (CIP) Rinse }

DEPENDENT_SEQUENCE CIP_RINSE

CONSTANTS
    RINSE_PASSES  = 3;
    MIN_COND      = 1.2;
    FLOW_MIN      = 25.0;

VARIABLES
    pass_idx      : I;
    total_samples : R;
    cond_samples  : R[5];

USER_LABELS
    cip_pump      : BO0001;
    drain_valve   : BO0002;
    cip_flow      : RI0001;
    conductivity  : RI0002;
    tank_empty    : BI0001;

STATEMENTS
    $$CIP_SETUP$$
    SET_ARRAY(cond_samples, 0.0);

    MONITOR
        WHEN (cip_flow < FLOW_MIN) DO
            SENDMSG("WARNING: Low CIP supply flow", 1);
    ENDMONITOR

    $$CIP_CYCLES$$
    FOR pass_idx := 1 TO RINSE_PASSES DO
        cip_pump := TRUE;
        WAIT 30;
        cond_samples[pass_idx] := conductivity;
        cip_pump := FALSE;
        drain_valve := TRUE;

        REPEAT
            WAIT 2;
        UNTIL tank_empty;

        drain_valve := FALSE;
    ENDFOR;

    total_samples := SUM_ARRAY(cond_samples);
    IF (total_samples / RINSE_PASSES) > MIN_COND THEN
        SENDMSG("CIP conductivity still above limit", 1);
    ELSE
        SENDMSG("CIP rinse verified clean", 2);
    ENDIF;

ENDSEQUENCE
`,
  },
  {
    id: 'exception-handler',
    label: 'Safety Exception Sequence (EXC)',
    filename: 'safety_exc.s',
    code: `{ Exception Sequence Block (EXC) — Safe State & Operator Notification }

EXCEPTION_SEQUENCE REACTOR_EXC

USER_LABELS
    feed_valve    : BO0001;
    steam_valve   : BO0002;
    vent_valve    : BO0003;
    pressure_pv   : RI0001;

STATEMENTS
    $$SAFE_SHUTDOWN$$
    feed_valve  := FALSE;
    steam_valve := FALSE;
    vent_valve  := TRUE;

    SET_SBXS(BIT_PATTERN(1, 2));

    IF BAD(pressure_pv) OR (OP_ERR <> 0) THEN
        SENDMSG("EXC: Sensor BAD or OM OP_ERR encountered during shutdown", 1);
    ELSE
        SENDMSG("EXC: Reactor placed in safe vent state", 1);
    ENDIF;

    DEACTIVATE(:REAC1:DRAIN_DEP);
    EXIT;

ENDSEQUENCE
`,
  },
  {
    id: 'diagnostics-demo',
    label: 'Diagnostics Showcase (Intentional Errors)',
    filename: 'diagnostics_demo.s',
    code: `{ Diagnostics Showcase: demonstrates Foxboro HLBL linter rules HLBL001-HLBL016 }

INDEPENDENT_SEQUENCE DIAG_TEST

CONSTANTS
    UNUSED_LIMIT = 99.5;
    MAX_VAL = 50.0;
    MAX_VAL = 60.0;

VARIABLES
    OP_ERR : I;
    counter : I;

USER_LABELS
    bad_input : BI0025;
    long_path : :VERY_LONG_COMPOUND_ID:BLK1.MEAS;

STATEMENTS
    $$TEST_STEP$$
    counter = 10;
    undeclared_var := counter + 1;
    MAX_VAL := 75.0;
    WAIT 5
    EXITLOOP;
    CALL missing_subroutine();
    GOTO UNDEFINED_TARGET;

    IF counter > MAX_VAL THEN
        SENDMSG("Unterminated string demo, 1);
    ENDWHILE;

    <<ORPHAN_LABEL>>
    WAIT 1;

ENDSEQUENCE
`,
  },
];
