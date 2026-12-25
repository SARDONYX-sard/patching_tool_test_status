Scriptname PTSF_TestActor extends Actor
{One actor of Patching Tool Test Status. It has one or more tests (the arrays below, one element for each):
an event that starts an animation that a patch added, and the event that the clip sends before its end.

An actor that repeats plays its tests again and again, from when the cell is loaded until it is reset. Then it
stands still until a chain of its row starts it. It shows nothing on the screen but when it is activated (talked
to): its results and the notes of its test. The others play when they are activated, and show the result; their notes
are shown to a player who sneaks.

  OK     the done event came: the state was entered, and the animation ran to its end
  NG     the done event did not come in time
  unknown event   the graph does not know the done event: the part is not installed, or was not patched. The
                  start event is sent anyway, so look if it plays

The motion itself must be looked at: an animation that is not found may still send the event.
The results are also written to the user log `PTSF` (My Games/Skyrim Special Edition/Logs/Script/User/PTSF.0.log,
needs bEnableLogging=1 and bEnableTrace=1 in [Papyrus]).}

String Property Label Auto
{e.g. "troll / FNIS"}
String[] Property Tests Auto
{e.g. "b", "s", "md", "rd"}
String[] Property StartEvents Auto
{Sent to the graph, e.g. "PTSF_Fnis_b"}
String[] Property DoneEvents Auto
{Sent by the clip before its end, e.g. "PTSF_Fnis_b_done"}
String[] Property Expected Auto
{What it should look like, e.g. "right arm up"}
String[] Property Notes Auto
{For people: the syntax of the patch, and what to look out for}
String[] Property Triggers Auto
{Events that the clip sends before the done event, in this order. All must come for the test to be OK}
String Property Mode = "event" Auto
{"event": wait for the done event. "look": only send the start event, a person tells. "variable": read the
variable of the graph. "paired": play PairIdle with Partner as the target. "offset": an offset arm on the
player, who walks. "furniture": sits on Seat, plays the start event, then StopEvent gets it up. "chair": sits
on Seat, and the start event is sent; a person tells. "alternate": each time, the animations of a group are replaced
by those of the next slot, by the functions of FNIS; a person tells}
Bool Property Repeats = False Auto
{Plays again and again?}
Int Property DefaultTests = 1 Auto
{How many of the tests are repeated in turn, from the first, if none is chosen}
Float Property Timeout = 12.0 Auto
{Seconds to wait for a done event}
String Property VariableName Auto
{For "variable", e.g. "PTSF_FnisVar" of FNIS AnimVar}
Int Property VariableValue Auto
{For "variable": the value that the patch gives it}
Actor Property Partner Auto
{For "paired": the second actor, in front of this one}
Bool Property PartnerTells = False Auto
{For "paired": the partner sends the done event too, and must, for the test to be OK}
Idle Property PairIdle Auto
{For "paired": an Idle with the event of the first actor, not in the tree of the Idles}
ObjectReference Property Seat Auto
{For "furniture" and "chair": also the linked reference, that the package of the actor sits on}
String Property StopEvent Auto
{For "furniture": the event of the clip that gets up. For "chair": what ends the animation}

String Property ActiveVariable = "" Auto
{For "furniture": a variable that the patcher switches as long as the actor sits (FNIS -AV), "": none}
Bool Property ActiveValue = True Auto
{For "furniture": the value of ActiveVariable then}

String Property OffsetHelp Auto
{For "offset": what the player has to do, and to look at}
String Property OffsetOff Auto
{For "offset": shown when it is switched off}

String Property AltPrefix Auto
{For "alternate": the AAprefix of the list}
String Property AltGroup Auto
{For "alternate", e.g. "_mtidle"}
Int Property AltGroupID Auto
{For "alternate": the number of the group}
String[] Property AltSlots Auto
{For "alternate": what each slot looks like}
String Property AltOfGame Auto
{For "alternate": the same for the idle of the game}
String Property AltRestart = "" Auto
{For "alternate": the start event of an animation that leaves the idle for a moment}

Bool Property HasHome = False Auto
{Goes back to HomeX, HomeY before a test, if it was moved: by its own motion or by others. Not one with a seat}
Float Property HomeX Auto
Float Property HomeY Auto
Float Property PartnerForward Auto
{For "paired": how far in front of this actor its partner stands}

Int current = -1 ; the test that is played, or was the last
Int chosen = -1 ; the only test to repeat, -1: the default ones in turn
Bool waiting = False ; for the done event of `current`
Bool offsetOn = False
String[] results
Int seatStep = 0 ; 0: not in use, 1: waits until it sits, 2: sits, 3: plays the animation
Bool gotUp = False ; of a furniture: the package does not make it sit down again by itself
Int seatSeconds = 0 ; waited in step 1
Bool byEvent = False ; a furniture that the actor did not use: only its events are played
Bool ownDone = False ; of "paired": who has sent the done event
Bool partnerDone = False
Int triggersCame = 0 ; how many of Triggers, in their order
Bool wrongOrder = False
Int altSlot = 0 ; 0: the idle of the game, then from 1 on those of AltSlots
Bool preparing = False ; the partner is brought back to life first
Bool stopped = False ; of an actor that repeats: reset, and not started since
Bool quiet = False ; the row tells the results
Bool wrongVariable = False ; ActiveVariable had another value than ActiveValue
Bool doneKnown = False ; does the graph know the done event of a furniture?

Event OnLoad()
	waiting = False
	seatStep = 0
	gotUp = False
	byEvent = False
	altSlot = 0 ; a new graph has the variables of the game
	If Repeats && !stopped
		RegisterForSingleUpdate(3.0) ; the graph needs a moment
	EndIf
EndEvent

Event OnActivate(ObjectReference akActionRef)
	If akActionRef != Game.GetPlayer()
		Return
	EndIf
	If Repeats
		String now = ""
		If stopped
			now = " (stopped)"
		EndIf
		ShowNotes(now)
	ElseIf Game.GetPlayer().IsSneaking()
		ShowNotes("")
	Else
		PlayOnce(False)
	EndIf
EndEvent

Event OnUpdate()
	If stopped
		Return
	EndIf
	If !Is3DLoaded()
		waiting = False ; OnLoad starts it again
		seatStep = 0
		Return
	EndIf
	If seatStep > 0
		UpdateSeat()
		Return
	EndIf
	If waiting
		If PartnerTells && ownDone
			Finish("NG (only the first actor played, not its partner)")
		ElseIf PartnerTells && partnerDone
			Finish("NG (only the partner played, not the first actor)")
		Else
			Finish("NG (no " + DoneEvents[current] + ")")
		EndIf
	EndIf
	If gotUp
		gotUp = False
		RegisterForSingleUpdate(6.0) ; if OnLoad does not come
		Renew(Self) ; enabled anew, it is on its seat at once
	ElseIf Repeats
		StartTest(NextTest())
	EndIf
EndEvent

Event OnAnimationEvent(ObjectReference akSource, String asEventName)
	If waiting && Triggers.Length > 0 && asEventName != DoneEvents[current]
		If triggersCame < Triggers.Length && asEventName == Triggers[triggersCame]
			triggersCame += 1
		Else
			wrongOrder = True
		EndIf
		Return
	EndIf
	If waiting && asEventName == DoneEvents[current]
		If PartnerTells
			If akSource == Partner
				partnerDone = True
			Else
				ownDone = True
			EndIf
			If !ownDone || !partnerDone
				Return
			EndIf
		EndIf
		If wrongVariable
			Finish(NoteVariable())
		ElseIf byEvent
			Finish("OK by its events, but it did not use the furniture itself")
		ElseIf wrongOrder
			Finish("NG (the triggers came in another order)")
		ElseIf triggersCame < Triggers.Length
			Finish("NG (no trigger " + Triggers[triggersCame] + ")")
		Else
			Finish("OK")
		EndIf
		If Repeats
			RegisterForSingleUpdate(1.5) ; to the end of the clip, and back to the idle
		Else
			UnregisterForUpdate()
		EndIf
	EndIf
EndEvent

; Plays the test of an actor that does not repeat. A partner that was killed is brought back first.
Function PlayOnce(Bool withoutNotification)
	If waiting || preparing
		Return
	EndIf
	preparing = True
	quiet = withoutNotification
	If Partner && Partner.IsDead()
		Renew(Partner)
		Int tries = 0
		While !Partner.Is3DLoaded() && tries < 20
			Utility.Wait(0.25)
			tries += 1
		EndWhile
		Utility.Wait(1.5) ; its graph needs a moment
	EndIf
	StartTest(0)
	preparing = False
EndFunction

; Is a test under way? False once it has a result.
Bool Function IsPlaying()
	Return waiting || preparing
EndFunction

; Was it reset, and not played since?
Bool Function IsReset()
	Return current < 0
EndFunction

Int Function NextTest()
	If chosen >= 0
		Return chosen
	EndIf
	Int next = current + 1
	If next >= DefaultTests
		next = 0
	EndIf
	Return next
EndFunction

Function StartTest(Int index)
	current = index
	String startEvent = StartEvents[index]
	If HasHome
		GoTo(Self, HomeX, HomeY, 180.0)
		If Partner && !Partner.IsDead()
			GoTo(Partner, HomeX, HomeY - PartnerForward, 0.0)
		EndIf
	EndIf

	If Mode == "variable"
		Int value = GetAnimationVariableInt(VariableName)
		If value == VariableValue
			Finish("OK (" + VariableName + " = " + value + ")")
		Else
			Finish("NG (" + VariableName + " = " + value + ", not " + VariableValue + ")")
		EndIf
	ElseIf Mode == "alternate"
		NextAlternate()
		RestartIdle()
	ElseIf Mode == "offset"
		ToggleOffset(startEvent)
	ElseIf Mode == "furniture" || Mode == "chair"
		If Mode == "furniture"
			doneKnown = RegisterForAnimationEvent(Self, DoneEvents[index])
		EndIf
		WaitUntilSitting(1.0)
	ElseIf Mode == "look"
		Debug.SendAnimationEvent(Self, startEvent)
		Finish("look: " + Expected[index])
		If Repeats
			RegisterForSingleUpdate(Timeout)
		EndIf
	ElseIf !RegisterForAnimationEvent(Self, DoneEvents[index])
		Debug.SendAnimationEvent(Self, startEvent)
		Finish("unknown event " + DoneEvents[index])
		If Repeats
			RegisterForSingleUpdate(Timeout)
		EndIf
	Else
		ownDone = False
		partnerDone = False
		triggersCame = 0
		wrongOrder = False
		Int position = 0
		While position < Triggers.Length
			RegisterForAnimationEvent(Self, Triggers[position])
			position += 1
		EndWhile
		If PartnerTells
			RegisterForAnimationEvent(Partner, DoneEvents[index]) ; if its graph does not know it, it never comes
		EndIf
		waiting = True
		RegisterForSingleUpdate(Timeout)
		If Mode != "paired"
			Debug.SendAnimationEvent(Self, startEvent)
		ElseIf !PlayIdleWithTarget(PairIdle, Partner)
			UnregisterForUpdate()
			Finish("NG (PlayIdleWithTarget was refused)")
		EndIf
	EndIf
EndFunction

; Puts an actor back where the plugin has it, if it is not there anymore.
Function GoTo(Actor who, Float x, Float y, Float angle) Global
	Float turned = Math.abs(who.GetAngleZ() - angle)
	If turned > 180.0
		turned = 360.0 - turned
	EndIf
	If Math.abs(who.GetPositionX() - x) > 10.0 || Math.abs(who.GetPositionY() - y) > 10.0
		who.SetPosition(x, y, 0.0)
	EndIf
	If turned > 5.0
		who.SetAngle(0.0, 0.0, angle)
	EndIf
EndFunction

Function WaitUntilSitting(Float seconds)
	seatStep = 1
	seatSeconds = 0
	RegisterForSingleUpdate(seconds)
EndFunction

; The steps of "furniture" and "chair". The package makes the actor sit down. When the cell is loaded it is on its
; seat at once, maybe before anyone looks: so the start event is sent too, to see all of it.
Function UpdateSeat()
	If seatStep == 1
		If GetSitState() == 3 ; sitting
			seatStep = 2
			RegisterForSingleUpdate(2.0)
		ElseIf seatSeconds >= 30
			seatStep = 0
			gotUp = Mode == "furniture"
			Finish("NG (did not sit down, sit state " + GetSitState() + ")")
			RegisterForSingleUpdate(5.0)
		Else
			seatSeconds += 1
			If seatSeconds == 5 && GetSitState() == 0
				Seat.Activate(Self, False) ; the package did nothing
			ElseIf seatSeconds == 10 && GetSitState() == 0 && Mode == "furniture"
				; This did nothing too. The events still show what the patcher made.
				byEvent = True
				SetPosition(Seat.GetPositionX(), Seat.GetPositionY(), Seat.GetPositionZ())
				SetAngle(0.0, 0.0, Seat.GetAngleZ())
				seatStep = 3
				Debug.SendAnimationEvent(Self, StartEvents[current])
				RegisterForSingleUpdate(Timeout)
				Return
			EndIf
			RegisterForSingleUpdate(1.0)
		EndIf
	ElseIf seatStep == 2
		seatStep = 3
		Debug.SendAnimationEvent(Self, StartEvents[current])
		If Mode == "chair"
			Finish("look: " + Expected[current])
		EndIf
		RegisterForSingleUpdate(Timeout)
	ElseIf Mode == "furniture"
		seatStep = 0
		gotUp = True
		waiting = doneKnown
		wrongVariable = ActiveVariable != "" && GetAnimationVariableBool(ActiveVariable) != ActiveValue
		Debug.SendAnimationEvent(Self, StopEvent)
		If !doneKnown && wrongVariable
			Finish(NoteVariable())
		ElseIf !doneKnown
			Finish("OK (sat down; unknown event " + DoneEvents[current] + ")")
		EndIf
		RegisterForSingleUpdate(Timeout)
	Else
		Debug.SendAnimationEvent(Self, StopEvent)
		WaitUntilSitting(3.0)
	EndIf
EndFunction

; ActiveVariable was not switched.
String Function NoteVariable()
	Return "NG (" + ActiveVariable + " was " + !ActiveValue + " while it sat, not " + ActiveValue + ")"
EndFunction

; The idle of the game, then that of each slot, and again. As a mod does it: the functions of FNIS (or of Dyn FNIS
; AA Functions) know where the slots of the mod begin, and set the variable of the group.
Function NextAlternate()
	String me = "Patching Tool Test Status"
	String variable = "FNISaa" + AltGroup
	altSlot += 1
	If altSlot > AltSlots.Length
		altSlot = 0
	EndIf
	If altSlot == 0
		SetAnimationVariableInt(variable, 0)
		Finish("look: " + AltLook())
		Return
	EndIf

	Int base = 0
	Int modID = FNIS_aa.GetAAmodID(AltPrefix, me)
	If modID >= 0
		base = FNIS_aa.GetGroupBaseValue(modID, AltGroupID, me)
	EndIf
	If base <= 0
		Finish("NG (FNIS_aa does not know " + AltPrefix + ": not patched, or no FNIS scripts)")
		Return
	EndIf
	FNIS_aa.SetAnimGroup(Self, AltGroup, base, altSlot - 1, me)
	Int wanted = base + altSlot - 1
	Int value = GetAnimationVariableInt(variable)
	If value == wanted
		Finish("the variable is OK, look: " + AltLook())
	Else
		Finish("NG (" + variable + " = " + value + ", not " + wanted + ")")
	EndIf
EndFunction

; A replaced animation is only chosen as the idle starts anew. That may take long: idles of other mods last 25 seconds,
; and those with `replaceOnLoop: false` go on forever. So leave the idle for a moment, and come back.
Function RestartIdle()
	If AltRestart == ""
		Return
	EndIf
	Debug.SendAnimationEvent(Self, AltRestart)
	Utility.Wait(1.0)
	Debug.SendAnimationEvent(Self, "IdleForceDefaultState")
EndFunction

; What an actor with alternate animations looks like now.
String Function AltLook()
	If altSlot == 0
		Return AltOfGame
	EndIf
	Return AltSlots[altSlot - 1]
EndFunction

; An offset arm shows while walking, and an actor without AI packages does not walk: the player does.
Function ToggleOffset(String startEvent)
	Actor player = Game.GetPlayer()
	If offsetOn
		Debug.SendAnimationEvent(player, "OffsetStop")
		offsetOn = False
		Debug.Notification(OffsetOff)
	Else
		Game.ForceThirdPerson()
		Debug.SendAnimationEvent(player, startEvent)
		offsetOn = True
		Debug.MessageBox(OffsetHelp)
		Finish("look at the player")
	EndIf
EndFunction

; Keeps the result of the current test. On the screen only if the player asked for it: many actors play at the same
; time. A result that is the same as before is not written again.
Function Finish(String result)
	waiting = False
	If results.Length != 8
		results = new String[8]
	EndIf
	If results[current] == result && Repeats
		Return
	EndIf
	results[current] = result
	String text = Label + " / " + Tests[current] + ": " + result
	If !Repeats && !quiet
		Debug.Notification(text)
	EndIf
	Debug.Trace("[PTSF] " + text, 0)
	Debug.OpenUserLog("PTSF")
	Debug.TraceUser("PTSF", text, 0)
EndFunction

; The result of a test, "" if it was not played yet.
String Function ResultOf(Int index)
	If results.Length != 8
		Return ""
	EndIf
	Return results[index]
EndFunction

; e.g. "b OK, s NG (no PTSF_Fnis_s_done), md -"
String Function Summary()
	String text = ""
	Int index = 0
	While index < Tests.Length
		If index > 0
			text += ", "
		EndIf
		String result = ResultOf(index)
		If result == ""
			result = "-"
		EndIf
		text += Tests[index] + " " + result
		index += 1
	EndWhile
	Return text
EndFunction

; The results, and the notes of the test that is played, or will be. For the others of an actor: let the menu of the
; row play only one of them.
Function ShowNotes(String now)
	Int index = current
	If index < 0
		index = 0
	EndIf
	If chosen >= 0
		index = chosen
	EndIf
	String text = Label + ": " + Summary() + now
	If index < Notes.Length
		text += "\n\n" + Tests[index] + ":\n" + Notes[index]
	EndIf
	Debug.MessageBox(text)
EndFunction

; Repeats only this test from the next start on, -1: the default ones in turn.
Function Choose(Int index)
	chosen = index
EndFunction

; Repeats from the first test on. All actors of a row get the same time (of Utility.GetCurrentRealTime), so that
; they start together.
Function StartRepeating(Float at)
	If !Repeats
		Return
	EndIf
	stopped = False
	waiting = False
	seatStep = 0
	current = -1
	Float seconds = at - Utility.GetCurrentRealTime()
	If seconds < 0.05
		seconds = 0.05
	EndIf
	RegisterForSingleUpdate(seconds)
EndFunction

; Alive, back at its place, with a new graph and without results. It stands still until it is started.
Function ResetTest()
	stopped = Repeats
	UnregisterForUpdate()
	waiting = False
	seatStep = 0
	altSlot = 0
	current = -1
	results = new String[8]
	If offsetOn
		Debug.SendAnimationEvent(Game.GetPlayer(), "OffsetStop")
		offsetOn = False
	EndIf
	If Partner
		Renew(Partner)
	EndIf
	Renew(Self)
EndFunction

Function Renew(Actor target) Global
	If target.IsDead()
		target.Resurrect()
	EndIf
	target.Disable(False)
	target.MoveToMyEditorLocation()
	target.Enable(False)
EndFunction
