# Dibuja recursos/clearit.png con las mismas formas que clearit.svg.
from PIL import Image, ImageDraw
k=4; im=Image.new("RGBA",(256*k,)*2,(0,0,0,0)); d=ImageDraw.Draw(im)
r=lambda x,y,w,h,q,**o: d.rounded_rectangle([x*k,y*k,(x+w)*k,(y+h)*k],q*k,**o)
r(12,12,232,232,52,fill="#6B1A64"); r(50,50,86,156,12,fill="#F6F4F7"); r(148,50,58,66,12,fill="#CFB9D0")
r(148,128,58,78,12,outline="#E08BD6",width=8*k)
im.resize((256,256),Image.LANCZOS).save("recursos/clearit.png")
