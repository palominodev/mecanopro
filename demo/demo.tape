# MecanoPro README demo. Run through demo/record.sh, never directly:
# it seeds the demo progress and sets XDG_DATA_HOME / MECANOPRO_DEMO_TEXT.
Output demo.gif

Set Shell bash
Set FontSize 16
Set Width 1400
Set Height 860
Set Padding 20
Set Framerate 12
Set TypingSpeed 140ms

Hide
Type "clear; ./mecanopro"
Enter
Sleep 1.5s
Show

# Galaxy map: the ship travels between planets.
Sleep 1.5s
Screenshot mapa.png
Left
Sleep 1s
Left
Sleep 1s
Right
Sleep 1s
Right
Sleep 1.2s

# Land on the current planet and open the observatory.
Enter
Sleep 800ms
Enter
Sleep 1.2s
Screenshot observatorio.png
Sleep 2.5s

# Lesson list, then start practice.
Sleep 1.2s
Enter
Sleep 1.2s

# Live typing in Spanish, with one deliberate mistake ("x" instead of "o").
Type "Quierez mehorar tu mevan"
Type "x"
Sleep 600ms
Type "ogra"
Screenshot practica.png
Type "dia¡?"
Sleep 3s
Screenshot resumen.png
Sleep 1s

Hide
Type "q"
