Scriptname PTSF_RowControl extends ObjectReference
{A pull chain at the end of a row of test actors. Without a Menu, it resets the row: the dead are alive again,
all are back at their places and stand still. With a Menu, it asks what the row should play, or shows the
results. With PlaysAll, it plays the tests of the row one after another. With StartsAll, all actors that repeat
start together.}

; Not PTSF_TestActor[]: the game binds the property when the scripts of the actors may not be there yet.
ObjectReference[] Property Actors Auto
{The test actors of the row}
String Property RowName Auto
{e.g. "FNIS"}
Message Property Menu Auto
{Its buttons: the default tests in turn, then each test (if Choices is not 0), then results, then close}
Int Property Choices = 0 Auto
{How many tests can be chosen}
String Property ResetText Auto
{Shown after the reset}
String Property PlayText Auto
{With PlaysAll: shown when it begins}
String Property StopText Auto
{With PlaysAll: shown when it is stopped}

Bool Property PlaysAll = False Auto
{Plays all actors in turn: each one starts when the one before it has its result. Then it shows the results}

Bool Property StartsAll = False Auto
{Starts all actors that repeat at the same time, again if they play already}

Bool busy = False
Bool playing = False ; all in turn; activated again, it stops

Event OnActivate(ObjectReference akActionRef)
	If akActionRef != Game.GetPlayer()
		Return
	EndIf
	If playing
		playing = False
		Debug.Notification(RowName + ": " + StopText)
		Return
	EndIf
	If busy
		Return
	EndIf
	busy = True
	If PlaysAll
		PlayRow()
	ElseIf StartsAll
		StartRow()
	ElseIf Menu
		Ask()
	Else
		ResetRow()
	EndIf
	busy = False
EndEvent

Function PlayRow()
	playing = True
	Debug.Notification(RowName + ": " + PlayText)
	Int position = 0
	While playing && position < Actors.Length
		PTSF_TestActor test = Actors[position] as PTSF_TestActor
		If test
			test.PlayOnce(True) ; if it is played already, waits for it
			While test.IsPlaying()
				Utility.Wait(0.5)
			EndWhile
			If test.IsReset() || !Is3DLoaded()
				playing = False ; by the other chain, or the player has left
				Return
			EndIf
			Utility.Wait(1.5) ; the done event comes shortly before the end
		EndIf
		position += 1
	EndWhile
	playing = False
	ShowResults()
EndFunction

Function Ask()
	Int button = Menu.Show(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
	Int first = 0 ; the button of the results
	If Choices > 0
		first = Choices + 1
	EndIf
	If button < first
		ChooseTest(button - 1)
	ElseIf button == first
		ShowResults()
	EndIf
EndFunction

Function ChooseTest(Int index)
	Int position = 0
	While position < Actors.Length
		PTSF_TestActor test = Actors[position] as PTSF_TestActor
		If test
			test.Choose(index)
		EndIf
		position += 1
	EndWhile
	StartRow()
EndFunction

Function StartRow()
	Float at = Utility.GetCurrentRealTime() + 1.0 ; time to tell all of them
	Int position = 0
	While position < Actors.Length
		PTSF_TestActor test = Actors[position] as PTSF_TestActor
		If test
			test.StartRepeating(at)
		EndIf
		position += 1
	EndWhile
EndFunction

Function ResetRow()
	Int position = 0
	While position < Actors.Length
		PTSF_TestActor test = Actors[position] as PTSF_TestActor
		If test
			test.ResetTest()
		EndIf
		position += 1
	EndWhile
	Debug.Notification(RowName + ": " + ResetText)
EndFunction

; A line for each actor. In more than one box if there are many: a box has room for about 8.
Function ShowResults()
	String text = RowName
	Int lines = 0
	Int position = 0
	While position < Actors.Length
		PTSF_TestActor test = Actors[position] as PTSF_TestActor
		String line
		If test
			line = test.Label + ": " + test.Summary()
		Else
			line = "actor " + position + ": no script"
		EndIf
		text += "\n" + line
		lines += 1
		position += 1
		If lines == 7 && position < Actors.Length
			Debug.MessageBox(text)
			text = RowName
			lines = 0
		EndIf
	EndWhile
	Debug.MessageBox(text)
EndFunction
