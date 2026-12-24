"""Shared scrolling screenshot compositor."""
from PIL import Image,ImageStat,ImageChops
def overlap_score(previous,current):
    """Score downward continuation between two equal-size RGB viewports."""
    h=current.height
    if h<24:return None
    a=previous.resize((48,h)).convert("L")
    b=current.resize((48,h)).convert("L")
    minimum=max(16,h//5)
    band=min(24,minimum)
    head=b.crop((0,0,48,band))
    def distance(x,y):
        return ImageStat.Stat(ImageChops.difference(x,y)).mean[0]
    offsets=sorted((distance(a.crop((0,start,48,start+band)),head),start)
                   for start in range(1,h-minimum+1))
    matches=[]
    for initial,start in offsets[:24]:
        if initial>12:break
        error=distance(a.crop((0,start,48,h)),b.crop((0,0,48,h-start)))
        matches.append((error,start))
    matches.sort()
    if not matches or matches[0][0]>8:return None
    if len(matches)>1 and matches[1][0]-matches[0][0]<.25:return None
    return matches[0]

class ScrollMosaic:
    def __init__(self,initial):
        self.image=initial.convert("RGB")
        self.previous=self.image
        self.x=self.y=self.left=self.top=0
        self.horizontal=None

    def add(self,incoming):
        current=incoming.convert("RGB")
        previous=self.previous
        if previous.size!=current.size:raise ValueError("截取区域尺寸发生变化")
        if ImageChops.difference(previous,current).getbbox() is None:return
        # Try a horizontal translation by rotating coordinates, and a negative
        # translation by exchanging the two comparison frames.
        moves=[]
        sideways=Image.Transpose.TRANSPOSE
        for old,new,horizontal in [(previous,current,False),
                                   (previous.transpose(sideways),current.transpose(sideways),True)]:
            if self.horizontal is not None and self.horizontal!=horizontal:continue
            for first,second,sign in ((old,new,1),(new,old,-1)):
                match=overlap_score(first,second)
                if match:
                    error,step=match
                    moves.append((error,step*sign if horizontal else 0,0 if horizontal else step*sign))
        moves.sort()
        if not moves or (len(moves)>1 and moves[1][0]-moves[0][0]<.25):
            raise ValueError("未找到唯一重叠区域，请减小滚动幅度")
        _,dx,dy=moves[0]
        x,y=self.x+dx,self.y+dy
        left=min(x,self.left)
        top=min(y,self.top)
        right=max(x+current.width,self.left+self.image.width)
        bottom=max(y+current.height,self.top+self.image.height)
        if (right-left)*(bottom-top)>100_000_000:raise ValueError("长截图超过像素上限")
        # Moving backwards through previously captured material must not append
        # duplicate pixels. Preserve the earliest copy of any overlap.
        if (right-left,bottom-top)!=self.image.size:
            out=Image.new("RGB",(right-left,bottom-top))
            out.paste(current,(x-left,y-top))
            out.paste(self.image,(self.left-left,self.top-top))
            self.image=out
        self.x,self.y,self.left,self.top=x,y,left,top
        self.previous=current
        self.horizontal=bool(dx)

def append_frame(previous,current):
    """Vertical continuation for callers holding only an accumulated image."""
    if previous.width!=current.width or previous.height<current.height:
        raise ValueError("截取区域尺寸发生变化")
    tail=previous.crop((0,previous.height-current.height,previous.width,previous.height))
    if ImageChops.difference(tail.convert("RGB"),current.convert("RGB")).getbbox() is None:return previous
    mosaic=ScrollMosaic(tail)
    mosaic.image=previous
    mosaic.y=previous.height-current.height
    mosaic.add(current)
    return mosaic.image

