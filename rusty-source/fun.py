from struct import unpack as up

o = open("test.obj", 'w')
f = open("lump_3.bin", 'rb')
o.write("o test\n")
for i in range(18737):
	v = up("3f", f.read(12))
	o.write("v {} {} {}\n".format(*v))
