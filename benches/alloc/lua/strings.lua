local n=0;for i=1,35000 do local s=string.format("item-%05d-%x",i,i);n=n+#s end;print(n)
