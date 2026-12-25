Scriptname FNIS_aa Hidden
{Only to compile: the declarations of the functions of FNIS that PTSF_TestActor calls. Not in the mod. In game they
are those of FNIS, or of Dyn FNIS AA Functions.}

Int Function GetAAmodID(String myAAprefix, String mod, Bool debugOutput = False) Global
	Return -1
EndFunction

Int Function GetGroupBaseValue(Int AAmodID, Int AAgroupID, String mod, Bool debugOutput = False) Global
	Return 0
EndFunction

Bool Function SetAnimGroup(Actor ac, String animGroup, Int base, Int number, String mod, Bool debugOutput = False) Global
	Return False
EndFunction
