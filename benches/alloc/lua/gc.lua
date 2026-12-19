local a=0;for k=1,35 do local t={} for i=1,14000 do t[i]={i,i+1} end;for i=1,#t do a=a+t[i][2]-t[i][1] end;collectgarbage("collect") end;print(a)
