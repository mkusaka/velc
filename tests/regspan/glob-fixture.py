from pathlib import Path
import sys
r=Path(sys.argv[1]);r.mkdir(exist_ok=True)
for name in ["a","z","É","中","猫","😸","xx","é猫","é","α","ω","é.txt","x猫x","Ａ","２","٢","　",".é","dir[A","dir[猫","["]:
    (r/name).touch()
for name in ["é","Ω","root"]:
    p=r/name
    p.mkdir()
    for label in ["éé","猫"]:
        (p/label).mkdir()
        (p/label/"a").touch()
