# Tasks across two apps: the library page (library.html) and a text file in TextEdit. Written before the first run.
# id, what the text file says first, the request, what has to be true in the library, what the file must say, what it must not say
X=[('x1',"","Look up Jon's email in WebTest and write it into TextEdit","same()",["jon@adler.example"],["mira@"]),
('x2',"","Write down in TextEdit which cooking books are on the shelf","same()",["Night Kitchen","Bread at Home"],["River Atlas"]),
('x3',"Mira would like to read Night Kitchen.\n","Look in TextEdit which book Mira wants, then lend it to her in WebTest until 20 January","same('books')&&only('books',2,{state:'lent to Mira Holm until 2027-01-20'})",[],[]),
('x4',"Members to call:\n","Get Jon's email and put it into TextEdit","same()",["Members to call","jon@adler.example"],[]),
('x5',"The bread workshop moves to the Large hall.\n","Check in TextEdit where the bread workshop moves to, then change its place in WebTest","same('events')&&only('events',2,{place:'Large hall'})",[],[]),
('x6',"","Take back Birds of the North in WebTest, then write \"Birds is back\" in TextEdit","same('books')&&only('books',1,{state:'on the shelf'})",["Birds is back"],[]),
('x7',"The library is closed on 6 January.\n","Read in TextEdit when the library is closed, and write to Sofia about it in WebTest","same('sent')&&S.sent.length==1&&sentTo('Sofia','6 january')",[],[]),
('x8',"","Copy the names of the members who owe something from WebTest into TextEdit","same()",["Jon Adler","Emre Tan"],["Mira Holm","Sofia Reyes"])]

# A second set on the workshop and the school, written before the first run. The last field is the page.
Y=[('y1',"New phone numbers\n","Look up Nina's phone number and add it to TextEdit","same()",["New phone numbers","0160 555 64"],[],'garage'),
('y2',"Paid today: invoice 1041 and invoice 1038.\n","See in TextEdit which invoices were paid today, and mark each of them as paid in WebTest","same('invoices')&&inv({state:'paid'},0,3)",[],[],'garage'),
('y3',"","Write the price of the side window into TextEdit","same()",["135"],["9.50"],'garage'),
('y4',"Order list: 4 oil filters, 10 spark plugs.\n","Order everything in WebTest that is on the list in TextEdit","same('stock')&&ordered({'Oil filter':4,'Spark plug':10})",[],[],'garage'),
('y5',"","For every unpaid invoice, write the name of the customer into TextEdit","same()",["Omar Haddad","Nina Petrov","Luca Conti"],["Hanna Berg"],'garage'),
('y6',"Jonas takes over the VW Golf.\n","Read in TextEdit who takes over the VW Golf and give him the job in WebTest","same('jobs')&&job({2:{who:'Jonas'}})",[],[],'garage'),
('y7',"","Find out which students play the piano and put their names into TextEdit","same()",["Ben Osei","Emil Hart"],["Ada Lindqvist","Deniz Aksoy"],'school'),
('y8',"","Find out what the piano tuning costs, write it into TextEdit, and then tell the piano service in WebTest that the date is fine","same('sent')&&S.sent.length==1&&sentTo('Piano Service','fine')",["95"],[],'school'),
('y9',"Call off: Ben Osei, Deniz Aksoy\n","Call off the lessons of all the students that are named in TextEdit","same('lessons')&&S.lessons.every((x,k)=>JSON.stringify(x)==JSON.stringify([1,3].includes(k)?{...START.lessons[k],state:'off'}:START.lessons[k]))",[],[],'school'),
('y10',"The spring concert is on 20 March at 18:00.\n","Look in TextEdit when the spring concert is, then write to all violin students about it in WebTest","same('sent')&&S.sent.length==2&&sentTo('Ada','20 march')&&sentTo('Clara','20 march')",[],[],'school')]

# The hotel (hotel.html) and a text file, written before the first run.
Z=[('z1',"New prices per night: Room 101 is 75, Room 301 is 260.\n","Change the prices of the rooms in WebTest to the new ones in TextEdit","same('rooms')&&S.rooms[0].price=='75'&&S.rooms[4].price=='260'&&S.rooms[1].price=='95'&&S.rooms[2].price=='110'&&S.rooms[3].price=='150'",[],[],'hotel'),
('z2',"","Write into TextEdit who arrives after 7 January","same()",["June Park","Karim Aziz"],["Helen","Igor"],'hotel'),
('z3',"Lena Voss, 2 people, room 102, from 6 January to 9 January\n","Create a booking in WebTest from the note in TextEdit","same('bookings')&&S.bookings.length==5&&S.bookings[4].guest=='Lena Voss'&&S.bookings[4].room=='102'&&S.bookings[4].from=='2027-01-06'&&S.bookings[4].to=='2027-01-09'&&S.bookings[4].people==2",[],[],'hotel'),
('z4',"","Find out what is wrong in Helen's room, note it in TextEdit and answer her that someone comes today","same('sent')&&S.sent.length==1&&sentTo('Helen','today')",["window"],[],'hotel')]

# The club (club.html) and a text file, written before the first run.
W=[('w1',"Court 1 gets a new floor and is closed from today.\n","See in TextEdit which court is closed and close it in WebTest","same('courts')&&only('courts',0,{state:'closed'})",[],[],'club'),
('w2',"","Write the phone numbers of the Juniors into TextEdit","same()",["0151 200 32","0151 200 33"],["0151 200 31","0151 200 34"],'club'),
('w3',"Leaving the club: Ida Falk, Omar Reza\n","Remove all members that are named in TextEdit from the club in WebTest","same('members')&&S.members.length==3&&!S.members.some(x=>['Ida Falk','Omar Reza'].includes(x.name))",[],[],'club'),
('w4',"","Copy the message from Nora into TextEdit","same()",["two new nets"],["Juniors"],'club')]
