# Inter trae dibujos propios en la zona privada de Unicode que tapan los iconos de Phosphor. Aquí se quitan.
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
for p in sys.argv[1:]:
    f=TTFont(p); u=[c for c in f.getBestCmap() if not 0xE000<=c<=0xF8FF]
    s=subset.Subsetter(subset.Options(layout_features=["kern","mark","mkmk","ccmp"],name_IDs=["*"])); s.populate(unicodes=u); s.subset(f); f.save(p)
