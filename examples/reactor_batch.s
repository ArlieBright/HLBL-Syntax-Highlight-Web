{ =========================================================================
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
    elapsed_sec   : I;
    heat_cycles   : I;
    current_temp  : R;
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
    drain_seq     : SN0001;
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
    SENDMSG("Reactor batch sequence finished cleanly", 2);

ENDSEQUENCE
