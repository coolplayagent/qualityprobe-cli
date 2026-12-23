"""A conforming implementation of the example service."""


class Refunds:
    def __init__(self):
        self.posts = {}

    def submit(self, key, amount):
        if amount >= 100:
            return "rejected"
        self.posts.setdefault(key, amount)
        return "accepted"

    def total(self):
        return sum(self.posts.values())
