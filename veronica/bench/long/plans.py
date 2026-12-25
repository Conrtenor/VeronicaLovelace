"""40 requests and what their plan has to look like. Written before any planner saw them.
python3 plans.py < output of `cargo run --example plans` . Kinds: find each one pick do end ("*" = any number of "do").
Each entry: request, the kinds that are right (several can be), words that must be in the plan, words that must not."""
import re,sys
P=[
("Reschedule my flight to the date that Yusuf proposes in his message",["find do"],["yusuf","reschedule"],[]),
("Return every parcel that arrived damaged",["each do"],["damaged","return"],[]),
("Pin the three posts about the marathon",["each do","one do"],["marathon","pin"],[]),
("Hang up and call Mum",["do do"],["hang up","call mum"],[]),
("Delete all screenshots older than a month but keep the ones of the map",["each do"],["screenshots","older","map"],[]),
("Sell the oldest of my bikes",["pick do"],["oldest","bikes","sell"],[]),
("Which train gets to Porto first, and from which platform does it leave?",["find find","find","pick find"],["porto","platform"],[]),
("Tell Aylin the code for the garage from my notes",["find do"],["code","garage","aylin"],[]),
("Subscribe to the cheapest plan that has no adverts",["pick do"],["cheapest","adverts","subscribe"],[]),
("Turn the volume down and close every window except the browser",["do each do","do do"],["volume","browser","close"],[]),
("Print the tickets for tonight twice",["do","each do","find do"],["tickets","twice"],[]),
("Mute everyone who posted more than ten times today",["each do"],["ten","mute"],[]),
("Swap my shift on Friday with the person who is free then",["find do"],["friday","swap","free"],[]),
("Put the address of the hotel into the event for the trip",["find do"],["address","hotel","event"],[]),
("Pay the smallest open invoice and send Greta the receipt",["pick do do"],["smallest","pay","greta"],[]),
("Invite Ozan, Mia and Theo to the picnic",["do do do","do"],["ozan","mia","theo"],[]),
("Add a chapter called Results after the introduction",["do"],["results","introduction"],[]),
("Refuse all requests from people I do not know",["each do"],["know","refuse"],[]),
("Find out who has the key and ask them to bring it on Sunday",["find do"],["key","sunday"],[]),
("Water plan: set the lawn to 20 minutes and the roses to 5",["do do"],["lawn","20","roses","5"],[]),
("Reply to the last message from the landlord that Tuesday suits me",["do","find do","one do"],["landlord","tuesday"],[]),
("Give each player who scored a goal one star",["each do"],["goal","star"],[]),
("Upgrade the seat with the most legroom",["pick do","one do","find do"],["legroom","upgrade"],[]),
("What did I spend on books in November?",["find"],["books","november"],[]),
("Copy the reference number from the bank's letter into the form",["find do"],["reference number","form"],[]),
("Empty the bin and restore the file budget first though",["do do"],["restore","budget","empty"],[]),
("Give everybody in the kitchen team Monday off and tell them",["each do do"],["kitchen","monday"],[]),
("Order the same pizza as last time",["find do","do"],["pizza"],[]),
("Remove the duplicates from my contacts",["each do","do"],["duplicate","contacts"],[]),
("Set a timer for as long as the pasta takes",["find do"],["pasta","timer"],[]),
("Tell all guests who eat no meat that there is a mushroom risotto",["each do"],["meat","risotto"],[]),
("Compare the two offers for the roof and accept the cheaper one",["pick do"],["cheapest","roof","accept"],[]),
("Is the pool open on New Year's Day?",["find"],["pool"],[]),
("Move the plant that needs the least light to the hall",["pick do","find do","one do"],["light","hall"],[]),
("Do not send the newsletter yet, only change its title to Spring",["do"],["spring"],["send"]),
("Apply for every job in Ghent that pays more than 3000 euros",["each do"],["ghent","3000","apply"],[]),
("Let Kemal know when the museum closes today",["find do"],["museum","kemal"],[]),
("Give the parcel for number 12 to whoever lives there",["find do"],["parcel","12"],[]),
("Mark the exercises that I got wrong and put them into the folder Repeat",["each do do"],["wrong","repeat"],[]),
("Book a table for as many people as said yes to the dinner",["find do"],["yes","table"],[]),
]
def shape(plan):
    parts=re.findall(r'(Find|Do|Pick|Each|End)\b(?=\s*[({,\]]|\b)',re.sub(r'"(?:[^"\\]|\\.)*"','""',plan))
    ones=re.findall(r'only_one: (true|false)',plan); out=[]
    for p in parts:
        if p=='Each': out.append('one' if ones.pop(0)=='true' else 'each')
        elif p!='End': out.append(p.lower())
    return ' '.join(out)
if __name__=='__main__':
    T=sys.stdin.read(); good=0
    for q,kinds,must,no in P:
        i=T.find('# '+q+'\n'); plan=T[i:].split('\n')[1] if i>=0 else 'MISSING'
        low=re.sub(r'BestRated','best rated',plan).lower(); s=shape(plan)
        why=[] if s in kinds else [f'shape {s}']
        why+=[f'no "{w}"' for w in must if w not in low]+[f'says "{w}"' for w in no if w in low]
        good+=not why
        if why or '-v' in sys.argv: print('WRONG' if why else 'ok   ',q,'|',', '.join(why),'|',plan[:260])
    print(good,'of',len(P))
